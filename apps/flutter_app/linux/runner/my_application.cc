#include "my_application.h"

#include <flutter_linux/flutter_linux.h>
#ifdef GDK_WINDOWING_X11
#include <gdk/gdkx.h>
#endif

#include "flutter/generated_plugin_registrant.h"
#include "tray_controller.h"
#include "tray_sni.h"

struct _MyApplication {
  GtkApplication parent_instance;
  char** dart_entrypoint_arguments;
  P2pTrayController tray;
  P2pTraySni sni;
};

G_DEFINE_TYPE(MyApplication, my_application, GTK_TYPE_APPLICATION)

static void toggle_main_window(MyApplication* self) { p2p_tray_toggle_window(&self->tray); }

static void quit_application(MyApplication* self) {
  p2p_tray_request_quit(&self->tray);
  g_application_quit(G_APPLICATION(self));
}

static void on_sni_activate(gpointer user_data) {
  toggle_main_window(MY_APPLICATION(user_data));
}

static void on_sni_quit(gpointer user_data) {
  quit_application(MY_APPLICATION(user_data));
}

static void tray_channel_method_cb(FlMethodChannel* channel,
                                   FlMethodCall* method_call,
                                   gpointer user_data) {
  (void)channel;
  MyApplication* self = MY_APPLICATION(user_data);
  const gchar* method = fl_method_call_get_name(method_call);
  if (g_strcmp0(method, "setAttention") == 0) {
    FlValue* args = fl_method_call_get_args(method_call);
    gboolean attention = FALSE;
    if (args != nullptr && fl_value_get_type(args) == FL_VALUE_TYPE_BOOL) {
      attention = fl_value_get_bool(args);
    }
    p2p_tray_sni_set_attention(&self->sni, attention);
G_GNUC_BEGIN_IGNORE_DEPRECATIONS
    if (self->tray.tray_icon != nullptr) {
      gtk_status_icon_set_tooltip_text(self->tray.tray_icon,
                                       attention ? "P2P-Chat (new messages)"
                                                 : "P2P-Chat");
    }
G_GNUC_END_IGNORE_DEPRECATIONS
    g_autoptr(FlMethodResponse) response =
        FL_METHOD_RESPONSE(fl_method_success_response_new(nullptr));
    fl_method_call_respond(method_call, response, nullptr);
    return;
  }
  g_autoptr(FlMethodResponse) response =
      FL_METHOD_RESPONSE(fl_method_not_implemented_response_new());
  fl_method_call_respond(method_call, response, nullptr);
}

// Called when first Flutter frame received.
static void first_frame_cb(MyApplication* self, FlView* view) {
  gtk_widget_show(gtk_widget_get_toplevel(GTK_WIDGET(view)));
}

static void on_window_show(GtkWidget* /*widget*/, gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  p2p_tray_sni_set_attention(&self->sni, FALSE);
G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  if (self->tray.tray_icon != nullptr) {
    gtk_status_icon_set_tooltip_text(self->tray.tray_icon, "P2P-Chat");
  }
G_GNUC_END_IGNORE_DEPRECATIONS
}

static gboolean on_window_delete_event(GtkWidget* /*widget*/, GdkEvent* /*event*/,
                                       gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  if (p2p_tray_should_hide_on_close(&self->tray) ||
      (!self->tray.quitting && self->sni.registered)) {
    p2p_tray_hide_window(&self->tray);
    return TRUE;
  }
  return FALSE;
}

static void on_tray_activate(GtkStatusIcon* /*status_icon*/, gpointer user_data) {
  toggle_main_window(MY_APPLICATION(user_data));
}

static void on_tray_popup_menu(GtkStatusIcon* status_icon, guint button,
                               guint activate_time, gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  GtkWidget* menu = gtk_menu_new();

  const gboolean visible = p2p_tray_window_is_visible(&self->tray);
  GtkWidget* toggle_item =
      gtk_menu_item_new_with_label(visible ? "Hide window" : "Show window");
  g_signal_connect_swapped(toggle_item, "activate", G_CALLBACK(toggle_main_window),
                           self);
  gtk_menu_shell_append(GTK_MENU_SHELL(menu), toggle_item);

  GtkWidget* sep = gtk_separator_menu_item_new();
  gtk_menu_shell_append(GTK_MENU_SHELL(menu), sep);

  GtkWidget* quit_item = gtk_menu_item_new_with_label("Quit");
  g_signal_connect_swapped(quit_item, "activate", G_CALLBACK(quit_application),
                           self);
  gtk_menu_shell_append(GTK_MENU_SHELL(menu), quit_item);

  gtk_widget_show_all(menu);
  G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  gtk_menu_popup(GTK_MENU(menu), nullptr, nullptr,
                 gtk_status_icon_position_menu, status_icon, button,
                 activate_time);
  G_GNUC_END_IGNORE_DEPRECATIONS
}

// Simple chat-bubble tray icon (16x16). Kept inline so it does not depend on
// icon theme availability.
static const char* k_tray_icon_xpm[] = {
    "16 16 3 1",
    "  c None",
    ". c #2E7D32",
    "o c #A5D6A7",
    "                ",
    "  ............  ",
    " .oooooooooooo. ",
    " .oo........oo. ",
    " .oo.oo..oo.oo. ",
    " .oo........oo. ",
    " .oo.oo..oo.oo. ",
    " .oo........oo. ",
    " .oooooooooooo. ",
    "  ...oooooo...  ",
    "    .oooo..     ",
    "    .oo..       ",
    "    ..          ",
    "                ",
    "                ",
    "                ",
};

static void setup_tray_icon(MyApplication* self) {
  // GtkStatusIcon is deprecated but available in GTK3 and works without extra
  // appindicator libraries. This is best-effort: if no tray is available the
  // window close button behaves normally.
  // Suppress deprecation warnings: the project builds with -Wall -Werror.
G_GNUC_BEGIN_IGNORE_DEPRECATIONS
  GdkPixbuf* pixbuf = gdk_pixbuf_new_from_xpm_data(k_tray_icon_xpm);
  if (pixbuf != nullptr) {
    self->tray.tray_icon = gtk_status_icon_new_from_pixbuf(pixbuf);
    g_object_unref(pixbuf);
  }
  if (self->tray.tray_icon == nullptr) {
    self->tray.tray_icon = gtk_status_icon_new_from_icon_name("mail-message-new");
  }
  if (self->tray.tray_icon == nullptr) {
    return;
  }
  gtk_status_icon_set_title(self->tray.tray_icon, "P2P-Chat");
  gtk_status_icon_set_tooltip_text(self->tray.tray_icon, "P2P-Chat");
  gtk_status_icon_set_visible(self->tray.tray_icon, TRUE);
  // Only treat the tray as usable when the host actually embeds it. This
  // avoids hiding the window with no restore path on desktops that don't show
  // legacy XEmbed status icons (common on Wayland).
  self->tray.tray_icon_embedded = gtk_status_icon_is_embedded(self->tray.tray_icon);
  g_signal_connect(self->tray.tray_icon, "notify::embedded",
                   G_CALLBACK(+[](GObject* obj, GParamSpec*, gpointer data) {
                     auto* self = static_cast<MyApplication*>(data);
                     self->tray.tray_icon_embedded =
                         gtk_status_icon_is_embedded(GTK_STATUS_ICON(obj));
                   }),
                   self);
  g_signal_connect(self->tray.tray_icon, "activate", G_CALLBACK(on_tray_activate),
                   self);
  g_signal_connect(self->tray.tray_icon, "popup-menu",
                   G_CALLBACK(on_tray_popup_menu), self);
G_GNUC_END_IGNORE_DEPRECATIONS
}

// Implements GApplication::activate.
static void my_application_activate(GApplication* application) {
  MyApplication* self = MY_APPLICATION(application);
  GtkWindow* window =
      GTK_WINDOW(gtk_application_window_new(GTK_APPLICATION(application)));
  self->tray.main_window = window;

  // Use a header bar only on GNOME, where CSD is expected. On KDE/other
  // desktops (including Wayland) prefer native/server-side decorations so the
  // window gets the normal minimize/maximize/close buttons.
  gboolean use_header_bar = FALSE;
#ifdef GDK_WINDOWING_X11
  GdkScreen* screen = gtk_window_get_screen(window);
  if (GDK_IS_X11_SCREEN(screen)) {
    const gchar* wm_name = gdk_x11_screen_get_window_manager_name(screen);
    if (g_strcmp0(wm_name, "GNOME Shell") == 0) {
      use_header_bar = TRUE;
    }
  } else
#endif
  {
    const char* desktop = g_getenv("XDG_CURRENT_DESKTOP");
    const char* session = g_getenv("XDG_SESSION_DESKTOP");
    const gboolean is_gnome =
        (desktop != NULL && g_strrstr(desktop, "GNOME") != NULL) ||
        (session != NULL && g_strrstr(session, "GNOME") != NULL);
    use_header_bar = is_gnome;
  }
  if (use_header_bar) {
    GtkHeaderBar* header_bar = GTK_HEADER_BAR(gtk_header_bar_new());
    gtk_widget_show(GTK_WIDGET(header_bar));
    gtk_header_bar_set_title(header_bar, "p2p_app_flutter");
    gtk_header_bar_set_show_close_button(header_bar, TRUE);
    gtk_window_set_titlebar(window, GTK_WIDGET(header_bar));
  } else {
    gtk_window_set_title(window, "p2p_app_flutter");
  }

  gtk_window_set_default_size(window, 1280, 720);
  g_signal_connect(window, "delete-event", G_CALLBACK(on_window_delete_event),
                   self);
  g_signal_connect(window, "show", G_CALLBACK(on_window_show), self);

  g_autoptr(FlDartProject) project = fl_dart_project_new();
  fl_dart_project_set_dart_entrypoint_arguments(
      project, self->dart_entrypoint_arguments);

  FlView* view = fl_view_new(project);
  GdkRGBA background_color;
  // Background defaults to black, override it here if necessary, e.g. #00000000
  // for transparent.
  gdk_rgba_parse(&background_color, "#000000");
  fl_view_set_background_color(view, &background_color);
  gtk_widget_show(GTK_WIDGET(view));
  gtk_container_add(GTK_CONTAINER(window), GTK_WIDGET(view));

  // Show the window when Flutter renders.
  // Requires the view to be realized so we can start rendering.
  g_signal_connect_swapped(view, "first-frame", G_CALLBACK(first_frame_cb),
                           self);
  gtk_widget_realize(GTK_WIDGET(view));

  fl_register_plugins(FL_PLUGIN_REGISTRY(view));

  g_autoptr(FlStandardMethodCodec) codec = fl_standard_method_codec_new();
  FlMethodChannel* tray_channel = fl_method_channel_new(
      fl_engine_get_binary_messenger(fl_view_get_engine(view)),
      "p2p_app_flutter/tray", FL_METHOD_CODEC(codec));
  fl_method_channel_set_method_call_handler(tray_channel, tray_channel_method_cb,
                                            g_object_ref(self), g_object_unref);

  setup_tray_icon(self);
  p2p_tray_sni_start(&self->sni, on_sni_activate, on_sni_quit, self);

  gtk_widget_grab_focus(GTK_WIDGET(view));
}

// Implements GApplication::local_command_line.
static gboolean my_application_local_command_line(GApplication* application,
                                                  gchar*** arguments,
                                                  int* exit_status) {
  MyApplication* self = MY_APPLICATION(application);
  // Strip out the first argument as it is the binary name.
  self->dart_entrypoint_arguments = g_strdupv(*arguments + 1);

  g_autoptr(GError) error = nullptr;
  if (!g_application_register(application, nullptr, &error)) {
    g_warning("Failed to register: %s", error->message);
    *exit_status = 1;
    return TRUE;
  }

  g_application_activate(application);
  *exit_status = 0;

  return TRUE;
}

// Implements GApplication::startup.
static void my_application_startup(GApplication* application) {
  // MyApplication* self = MY_APPLICATION(object);

  // Perform any actions required at application startup.

  G_APPLICATION_CLASS(my_application_parent_class)->startup(application);
}

// Implements GApplication::shutdown.
static void my_application_shutdown(GApplication* application) {
  // MyApplication* self = MY_APPLICATION(object);

  // Perform any actions required at application shutdown.

  G_APPLICATION_CLASS(my_application_parent_class)->shutdown(application);
}

// Implements GObject::dispose.
static void my_application_dispose(GObject* object) {
  MyApplication* self = MY_APPLICATION(object);
  p2p_tray_sni_stop(&self->sni);
  g_clear_pointer(&self->dart_entrypoint_arguments, g_strfreev);
  g_clear_object(&self->tray.tray_icon);
  G_OBJECT_CLASS(my_application_parent_class)->dispose(object);
}

static void my_application_class_init(MyApplicationClass* klass) {
  G_APPLICATION_CLASS(klass)->activate = my_application_activate;
  G_APPLICATION_CLASS(klass)->local_command_line =
      my_application_local_command_line;
  G_APPLICATION_CLASS(klass)->startup = my_application_startup;
  G_APPLICATION_CLASS(klass)->shutdown = my_application_shutdown;
  G_OBJECT_CLASS(klass)->dispose = my_application_dispose;
}

static void my_application_init(MyApplication* self) {
  p2p_tray_init(&self->tray);
  p2p_tray_sni_init(&self->sni);
}

MyApplication* my_application_new() {
  // Set the program name to the application ID, which helps various systems
  // like GTK and desktop environments map this running application to its
  // corresponding .desktop file. This ensures better integration by allowing
  // the application to be recognized beyond its binary name.
  g_set_prgname(APPLICATION_ID);

  return MY_APPLICATION(g_object_new(my_application_get_type(),
                                     "application-id", APPLICATION_ID, "flags",
                                     G_APPLICATION_NON_UNIQUE, nullptr));
}
