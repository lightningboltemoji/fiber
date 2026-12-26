import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib


class ScreenReader:
    """What one is told of an app, over the accessibility bus."""

    def __init__(self, process):
        self.process = process
        self.events = GLib.MainContext.default()
        self.heard = []
        shown = lambda event, *_: event.detail1 and self.heard.append(event.source.get_name())
        self.listener = Atspi.EventListener.new(shown, None)
        self.listener.register("object:state-changed:showing")

    def catch_up(self):
        while self.events.pending():
            self.events.iteration(False)

    def all(self, node=None):
        if node is None:
            # What it kept of the tree is only brought up to date by events.
            self.catch_up()
            desktop = Atspi.get_desktop(0)
            desktop.clear_cache()
            apps = [desktop.get_child_at_index(i) for i in range(desktop.get_child_count())]
            is_it = lambda app: app and app.get_process_id() == self.process
            node = next(filter(is_it, apps), None)
        if node is None:
            return
        yield node
        for i in range(node.get_child_count()):
            if child := node.get_child_at_index(i):
                yield from self.all(child)

    def find(self, name, role):
        for node in self.all():
            if (node.get_name(), node.get_role_name()) == (name, role):
                return node

    def focused(self):
        """In the UI, which comes before the page."""
        is_focused = lambda node: node.get_state_set().contains(Atspi.StateType.FOCUSED)
        node = next(filter(is_focused, self.all()), None)
        return node and (node.get_role_name(), node.get_name())

    def text_in(self, name):
        return Atspi.Text.get_text(self.find(name, "entry").get_text_iface(), 0, -1)

    def press(self, name, role):
        self.find(name, role).get_action_iface().do_action(0)
