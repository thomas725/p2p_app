// Headless integration smoke test for the Linux tray/window controller.
//
// Runs under Xvfb. It exercises the same close-to-tray decision and
// hide/show/quit state machine used by the real GTK runner, without needing a
// built Flutter engine. Output is a small stable protocol that the shell test
// asserts on.
//
// This file intentionally reuses tray_controller.h rather than copying logic.
#include "tray_controller.h"

#include <stdio.h>
#include <string.h>

static void on_visibility(GtkWidget* widget, gpointer data) {
  (void)data;
  printf("WINDOW_VISIBLE=%d\n", gtk_widget_get_visible(widget) ? 1 : 0);
  fflush(stdout);
}

static gboolean step_hide(gpointer data) {
  p2p_tray_hide_window((P2pTrayController*)data);
  return FALSE;
}

static gboolean step_show(gpointer data) {
  p2p_tray_show_window((P2pTrayController*)data);
  return FALSE;
}

static gboolean step_close(gpointer data) {
  P2pTrayController* self = (P2pTrayController*)data;
  // Simulate the close-button decision used by the runner.
  if (p2p_tray_should_hide_on_close(self)) {
    p2p_tray_hide_window(self);
    printf("CLOSE_ACTION=hide\n");
  } else {
    printf("CLOSE_ACTION=close\n");
  }
  fflush(stdout);
  return FALSE;
}

static gboolean step_quit(gpointer data) {
  P2pTrayController* self = (P2pTrayController*)data;
  p2p_tray_request_quit(self);
  printf("QUITTING=%d\n", self->quitting ? 1 : 0);
  fflush(stdout);
  gtk_main_quit();
  return FALSE;
}

int main(int argc, char** argv) {
  gtk_init(&argc, &argv);

  P2pTrayController app;
  p2p_tray_init(&app);

  GtkWindow* window = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
  app.main_window = window;
  gtk_window_set_title(window, "p2p_app_flutter");
  gtk_window_set_default_size(window, 200, 100);
  g_signal_connect(window, "show", G_CALLBACK(on_visibility), NULL);
  g_signal_connect(window, "hide", G_CALLBACK(on_visibility), NULL);
  gtk_widget_show_all(GTK_WIDGET(window));

  // Attach a real GtkStatusIcon so the close decision is exercised with a
  // present tray icon (the actual runner does the same). In headless Xvfb this
  // may or may not be embedded, but the object exists.
G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  static const char* icon_xpm[] = {
      "16 16 2 1", "  c None", ". c #2E7D32",
      "                ", "  ............  ", " .            . ",
      " .            . ", " .  ..    ..  . ", " .  ..    ..  . ",
      " .            . ", " .            . ", " .  ........  . ",
      " .   ......   . ", " .            . ", " .            . ",
      "  ............  ", "      ..        ", "     .          ",
      "                ",
  };
  GdkPixbuf* pixbuf = gdk_pixbuf_new_from_xpm_data(icon_xpm);
  if (pixbuf != NULL) {
    app.tray_icon = gtk_status_icon_new_from_pixbuf(pixbuf);
    g_object_unref(pixbuf);
  }
  if (app.tray_icon == NULL) {
    app.tray_icon = gtk_status_icon_new_from_icon_name("mail-message-new");
  }
  if (app.tray_icon != NULL) {
    gtk_status_icon_set_title(app.tray_icon, "P2P-Chat");
    gtk_status_icon_set_tooltip_text(app.tray_icon, "P2P-Chat");
    gtk_status_icon_set_visible(app.tray_icon, TRUE);
    // Xvfb has no system tray manager, so embedding is not reported. Force the
    // controller flag to exercise the close-to-tray state machine.
    app.tray_icon_embedded = TRUE;
  }
G_GNUC_END_IGNORE_DEPRECATIONS

  printf("TRAY=%s\n", app.tray_icon != NULL ? "yes" : "no");
  printf("TRAY_EMBEDDED=%s\n", app.tray_icon_embedded ? "yes" : "no");
  printf("READY\n");
  fflush(stdout);

  const gboolean selftest = argc > 1 && strcmp(argv[1], "--selftest") == 0;
  if (selftest) {
    g_timeout_add(100, step_hide, &app);
    g_timeout_add(200, step_show, &app);
    g_timeout_add(300, step_close, &app);
    g_timeout_add(400, step_quit, &app);
  }

  gtk_main();
  printf("DONE\n");
  fflush(stdout);
  return 0;
}
