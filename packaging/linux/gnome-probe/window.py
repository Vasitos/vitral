import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk

app = Gtk.Application()
app.connect("activate", lambda a: Gtk.ApplicationWindow(application=a, title="probe").present())
app.run()
