/* giver <address of a file>...   A small window of another program (spec §6.4.6), out of which the pointer pulls files. Like the
 * file managers of GTK it allows a copy and a move. It prints what it is told in the end, "copy", "move" or "nothing", and
 * before that "delete" when it is to delete at home what was pulled out. */
#include <gtk/gtk.h>

static char **files; /* a NULL ends them, as it ends argv */

static void hand_over(GtkWidget *w, GdkDragContext *c, GtkSelectionData *data, guint i, guint t, gpointer u) {
  gtk_selection_data_set_uris(data, files);
}

static void told_to_delete(GtkWidget *w, GdkDragContext *c, gpointer u) { g_print("delete\n"); }

static void end(GtkWidget *w, GdkDragContext *c, gpointer u) {
  GdkDragAction done = gdk_drag_context_get_selected_action(c);
  g_print("%s\n", done == GDK_ACTION_COPY ? "copy" : done == GDK_ACTION_MOVE ? "move" : "nothing");
}

int main(int count, char **words) {
  GtkTargetEntry list = {"text/uri-list", 0, 0};
  gtk_init(&count, &words);
  files = words + 1;
  GtkWidget *window = gtk_window_new(GTK_WINDOW_POPUP), *box = gtk_event_box_new();
  gtk_window_set_title(GTK_WINDOW(window), "giver");
  gtk_container_add(GTK_CONTAINER(box), gtk_label_new("pull me"));
  gtk_container_add(GTK_CONTAINER(window), box);
  gtk_drag_source_set(box, GDK_BUTTON1_MASK, &list, 1, GDK_ACTION_COPY | GDK_ACTION_MOVE);
  g_signal_connect(box, "drag-data-get", G_CALLBACK(hand_over), NULL);
  g_signal_connect(box, "drag-data-delete", G_CALLBACK(told_to_delete), NULL);
  g_signal_connect(box, "drag-end", G_CALLBACK(end), NULL);
  gtk_widget_set_size_request(window, 130, 50);
  gtk_window_move(GTK_WINDOW(window), 0, 0);
  gtk_widget_show_all(window);
  gtk_main();
  return 0;
}
