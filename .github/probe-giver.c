/* The probe for P4.106: a small window of another program, out of which the pointer pulls files or a link. It allows a copy and a move,
 * as the file managers of GTK do, and says what GTK tells it, a line each: "begin" · "DELETE", it is to delete what was pulled out ·
 * "failed <why>" · "end <action>", 0 nothing, 2 a copy, 4 a move.
 * giver files|link <address>... */
#include <gtk/gtk.h>
#include <stdio.h>
#include <string.h>

static char **given; /* the addresses; behind the last one stands the NULL that ends argv */

static void begin(GtkWidget *w, GdkDragContext *c, gpointer u) { puts("begin"); fflush(stdout); }
static void told_to_delete(GtkWidget *w, GdkDragContext *c, gpointer u) { puts("DELETE"); fflush(stdout); }
static void end(GtkWidget *w, GdkDragContext *c, gpointer u) { printf("end %d\n", (int)gdk_drag_context_get_selected_action(c)); fflush(stdout); }

/* TRUE: nothing more to do, so GTK shows no picture that flies back. */
static gboolean failed(GtkWidget *w, GdkDragContext *c, GtkDragResult why, gpointer u) {
  printf("failed %d\n", (int)why);
  fflush(stdout);
  return TRUE;
}

static void get(GtkWidget *w, GdkDragContext *c, GtkSelectionData *s, guint kind, guint t, gpointer u) {
  if (kind == 1) gtk_selection_data_set_uris(s, given);
  else if (kind == 2) gtk_selection_data_set_text(s, given[0], -1);
  else gtk_selection_data_set(s, gtk_selection_data_get_target(s), 8, (const guchar *)given[0], (gint)strlen(given[0]));
}

int main(int count, char **words) {
  GtkTargetEntry files[] = {{"text/uri-list", 0, 1}, {"text/plain", 0, 2}, {"x-special/gnome-icon-list", 0, 3}};
  GtkTargetEntry link[] = {{"_NETSCAPE_URL", 0, 3}, {"text/x-moz-url", 0, 3}, {"text/plain", 0, 2}, {"UTF8_STRING", 0, 2}, {"text/html", 0, 3}};
  gtk_init(&count, &words);
  if (count < 3) return 2;
  given = words + 2;
  GtkWidget *window = gtk_window_new(GTK_WINDOW_POPUP), *box = gtk_event_box_new();
  gtk_container_add(GTK_CONTAINER(box), gtk_label_new("pull me"));
  gtk_container_add(GTK_CONTAINER(window), box);
  if (strcmp(words[1], "files") == 0) gtk_drag_source_set(box, GDK_BUTTON1_MASK, files, 3, GDK_ACTION_COPY | GDK_ACTION_MOVE);
  else gtk_drag_source_set(box, GDK_BUTTON1_MASK, link, 5, GDK_ACTION_COPY | GDK_ACTION_MOVE);
  g_signal_connect(box, "drag-begin", G_CALLBACK(begin), NULL);
  g_signal_connect(box, "drag-data-get", G_CALLBACK(get), NULL);
  g_signal_connect(box, "drag-data-delete", G_CALLBACK(told_to_delete), NULL);
  g_signal_connect(box, "drag-failed", G_CALLBACK(failed), NULL);
  g_signal_connect(box, "drag-end", G_CALLBACK(end), NULL);
  gtk_window_move(GTK_WINDOW(window), 0, 0);
  gtk_widget_set_size_request(window, 130, 50);
  gtk_widget_show_all(window);
  gtk_main();
  return 0;
}
