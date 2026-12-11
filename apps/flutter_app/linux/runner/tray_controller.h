#ifndef P2P_TRAY_CONTROLLER_H_
#define P2P_TRAY_CONTROLLER_H_

#include <gtk/gtk.h>

// Small tray/window controller shared by the Linux desktop runner and the
// Xvfb smoke test. Kept as plain C so the GTK runner (C++) and the smoke test
// (C) can both use it. All functions are side-effecting GTK calls except the
// close decision, which is pure.
typedef struct {
  GtkWindow* main_window;
  GtkStatusIcon* tray_icon;
  gboolean quitting;
  // TRUE when a tray icon is actually available to restore the window
  // (embedded/usable). Prevents hiding the window with no way back.
  gboolean tray_icon_embedded;
} P2pTrayController;

static inline void p2p_tray_init(P2pTrayController* self) {
  self->main_window = NULL;
  self->tray_icon = NULL;
  self->quitting = FALSE;
  self->tray_icon_embedded = FALSE;
}

static inline void p2p_tray_show_window(P2pTrayController* self) {
  if (self->main_window == NULL) {
    return;
  }
  gtk_widget_show(GTK_WIDGET(self->main_window));
  gtk_window_present(self->main_window);
}

static inline void p2p_tray_hide_window(P2pTrayController* self) {
  if (self->main_window == NULL) {
    return;
  }
  gtk_widget_hide(GTK_WIDGET(self->main_window));
}

static inline void p2p_tray_toggle_window(P2pTrayController* self) {
  if (self->main_window == NULL) {
    return;
  }
  if (gtk_widget_get_visible(GTK_WIDGET(self->main_window))) {
    p2p_tray_hide_window(self);
  } else {
    p2p_tray_show_window(self);
  }
}

static inline gboolean p2p_tray_window_is_visible(const P2pTrayController* self) {
  return self->main_window != NULL &&
         gtk_widget_get_visible(GTK_WIDGET(self->main_window));
}

// Returns TRUE when the window-close event should be suppressed (window hidden
// to tray) and FALSE when the close should proceed normally.
static inline gboolean p2p_tray_should_hide_on_close(const P2pTrayController* self) {
  return !self->quitting && self->tray_icon != NULL && self->tray_icon_embedded;
}

static inline void p2p_tray_request_quit(P2pTrayController* self) {
  self->quitting = TRUE;
}

#endif  // P2P_TRAY_CONTROLLER_H_
