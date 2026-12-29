//! `vitral-panel --rename file name`: the small window that opens from the menu of a desktop icon.
use crate::theme::{self, Theme, strong};
use eframe::egui::{self, Align, Key, Layout, RichText, Ui, text::{CCursor, CCursorRange}, vec2};
use std::{fs, path::{Path, PathBuf}};
use vitral::tr;

struct Rename {
    file: PathBuf,
    name: String,
    theme: Theme,
    error: Option<String>,
    started: bool,
}

fn is_shortcut(file: &Path) -> bool {
    file.extension().is_some_and(|e| e == "desktop")
}

/// Changes the name inside a shortcut, in every language.
fn retitle(text: &str, name: &str) -> String {
    let (mut inside, mut out) = (false, String::new());
    for line in text.lines() {
        if line.starts_with('[') {
            inside = line.trim() == "[Desktop Entry]";
        }
        let key = line.split('=').next().unwrap_or_default().trim();
        if inside && key.starts_with("Name[") {
            continue;
        }
        out += &if inside && key == "Name" { format!("Name={name}\n") } else { format!("{line}\n") };
    }
    out
}

/// A shortcut shows the name it has inside: that is the one that changes, not the one of the file.
fn rename(file: &Path, name: &str) -> Result<(), String> {
    let name = name.trim();
    let err = |e: std::io::Error| e.to_string();
    if name.is_empty() {
        return Err(tr!("Write a name.").into());
    }
    if is_shortcut(file) {
        let (text, mode) = (fs::read_to_string(file).map_err(err)?, fs::metadata(file).map_err(err)?.permissions());
        vitral::config::write_file(file, &retitle(&text, name))?;
        return fs::set_permissions(file, mode).map_err(err);
    }
    if name.contains(std::path::is_separator) || name == "." || name == ".." {
        return Err(tr!("A name cannot have “/”.").into());
    }
    let to = file.with_file_name(name);
    if to == file {
        return Ok(());
    }
    // Renaming over another file would delete it.
    if fs::symlink_metadata(&to).is_ok() {
        return Err(tr!("There is already something called “{0}”.", name));
    }
    fs::rename(file, to).map_err(err)
}

impl Rename {
    fn show(&mut self, ui: &mut Ui) {
        let mut done = ui.input(|i| i.key_pressed(Key::Escape));
        egui::Frame::new().inner_margin(20).show(ui, |ui| {
            let title = ui.label(strong(tr!("New name"), 18.)).id;
            ui.add_space(4.);
            let mut edit = egui::TextEdit::singleline(&mut self.name).desired_width(f32::INFINITY).margin(vec2(10., 8.)).show(ui);
            let field = edit.response.response.labelled_by(title);
            if !std::mem::replace(&mut self.started, true) {
                field.request_focus();
                // The end, like “.txt”, is almost never what changes.
                let whole = self.name.chars().count();
                let end = if is_shortcut(&self.file) { whole } else { Path::new(&self.name).file_stem().map_or(whole, |s| s.to_string_lossy().chars().count()) };
                edit.state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(end))));
                edit.state.store(ui.ctx(), field.id);
            }
            ui.add(egui::Label::new(RichText::new(self.error.as_deref().unwrap_or_default()).color(self.theme.error)).truncate());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if ui.add(self.theme.primary(tr!("Rename").into())).clicked() || enter {
                    match rename(&self.file, &self.name) {
                        Ok(()) => done = true,
                        Err(e) => self.error = Some(e),
                    }
                }
                done |= ui.button(tr!("Cancel")).clicked();
            });
        });
        if done {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for Rename {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.show(ui);
    }
}

pub fn run(file: PathBuf, name: String) -> eframe::Result {
    // Another name than the panel's: a click on the icon next to the clock would bring this one instead.
    let view = egui::ViewportBuilder::default().with_app_id("vitral-rename").with_title(tr!("Rename")).with_inner_size([420., 178.]).with_resizable(false);
    eframe::run_native("vitral-rename", eframe::NativeOptions { viewport: view, ..Default::default() }, Box::new(|cc| {
        let theme = theme::apply(&cc.egui_ctx);
        Ok(Box::new(Rename { file, name, theme, error: None, started: false }))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renames_without_losing_anything() {
        let dir = std::env::temp_dir().join(format!("vitral-rename-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let [a, b, app] = ["a.txt", "b.txt", "app.desktop"].map(|n| dir.join(n));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        for bad in ["", "  ", "..", "x/y", "b.txt"] {
            assert!(rename(&a, bad).is_err(), "{bad:?}");
        }
        assert_eq!([&a, &b].map(|f| fs::read_to_string(f).unwrap()), ["a", "b"]);
        rename(&a, "a.txt").unwrap();
        rename(&a, " new ñ.txt ").unwrap();
        assert_eq!(fs::read_to_string(dir.join("new ñ.txt")).unwrap(), "a");

        fs::write(&app, "[Desktop Entry]\nName=Old\nName[es]=Viejo\nExec=x\n[Desktop Action new]\nName=New window\n").unwrap();
        rename(&app, "My/app").unwrap();
        assert_eq!(fs::read_to_string(&app).unwrap(), "[Desktop Entry]\nName=My/app\nExec=x\n[Desktop Action new]\nName=New window\n");
        fs::remove_dir_all(&dir).unwrap();
    }
}
