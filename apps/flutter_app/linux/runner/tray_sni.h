#ifndef P2P_TRAY_SNI_H_
#define P2P_TRAY_SNI_H_

// Minimal StatusNotifierItem (SNI) tray for KDE/Wayland desktops.
// Uses GIO/DBus only (no libappindicator dependency). Provides left-click
// activate (toggle window) and a ContextMenu method that shows a GTK menu.
// This is best-effort: if no StatusNotifierWatcher is present, registration
// fails and the caller can fall back to GtkStatusIcon.

#include <gio/gio.h>
#include <gtk/gtk.h>
#include <unistd.h>

typedef struct {
  GDBusConnection* bus;
  guint owner_id;
  guint object_id;
  gchar* bus_name;
  gboolean registered;
  void (*on_activate)(gpointer user_data);
  void (*on_context_menu)(gpointer user_data);
  gpointer user_data;
} P2pTraySni;

static inline void p2p_tray_sni_init(P2pTraySni* self) {
  self->bus = NULL;
  self->owner_id = 0;
  self->object_id = 0;
  self->bus_name = NULL;
  self->registered = FALSE;
  self->on_activate = NULL;
  self->on_context_menu = NULL;
  self->user_data = NULL;
}

static const gchar kP2pSniXml[] =
    "<node>"
    "  <interface name='org.kde.StatusNotifierItem'>"
    "    <method name='Activate'>"
    "      <arg type='i' name='x' direction='in'/>"
    "      <arg type='i' name='y' direction='in'/>"
    "    </method>"
    "    <method name='SecondaryActivate'>"
    "      <arg type='i' name='x' direction='in'/>"
    "      <arg type='i' name='y' direction='in'/>"
    "    </method>"
    "    <method name='ContextMenu'>"
    "      <arg type='i' name='x' direction='in'/>"
    "      <arg type='i' name='y' direction='in'/>"
    "    </method>"
    "    <method name='Scroll'>"
    "      <arg type='i' name='delta' direction='in'/>"
    "      <arg type='s' name='orientation' direction='in'/>"
    "    </method>"
    "    <property name='Category' type='s' access='read'/>"
    "    <property name='Id' type='s' access='read'/>"
    "    <property name='Title' type='s' access='read'/>"
    "    <property name='Status' type='s' access='read'/>"
    "    <property name='ItemIsMenu' type='b' access='read'/>"
    "    <property name='IconName' type='s' access='read'/>"
    "    <property name='Menu' type='o' access='read'/>"
    "  </interface>"
    "</node>";

static inline void p2p_tray_sni_method_call(
    GDBusConnection* connection, const gchar* sender, const gchar* object_path,
    const gchar* interface_name, const gchar* method_name, GVariant* parameters,
    GDBusMethodInvocation* invocation, gpointer user_data) {
  (void)connection;
  (void)sender;
  (void)object_path;
  (void)interface_name;
  (void)parameters;
  P2pTraySni* self = (P2pTraySni*)user_data;
  if (g_strcmp0(method_name, "Activate") == 0 ||
      g_strcmp0(method_name, "SecondaryActivate") == 0) {
    if (self->on_activate != NULL) self->on_activate(self->user_data);
    g_dbus_method_invocation_return_value(invocation, NULL);
    return;
  }
  if (g_strcmp0(method_name, "ContextMenu") == 0) {
    if (self->on_context_menu != NULL) self->on_context_menu(self->user_data);
    g_dbus_method_invocation_return_value(invocation, NULL);
    return;
  }
  if (g_strcmp0(method_name, "Scroll") == 0) {
    g_dbus_method_invocation_return_value(invocation, NULL);
    return;
  }
  g_dbus_method_invocation_return_error_literal(
      invocation, G_DBUS_ERROR, G_DBUS_ERROR_UNKNOWN_METHOD, "Unknown method");
}

static inline GVariant* p2p_tray_sni_get_property(
    GDBusConnection* connection, const gchar* sender, const gchar* object_path,
    const gchar* interface_name, const gchar* property_name, GError** error,
    gpointer user_data) {
  (void)connection;
  (void)sender;
  (void)object_path;
  (void)interface_name;
  (void)error;
  (void)user_data;
  if (g_strcmp0(property_name, "Category") == 0)
    return g_variant_new_string("Communications");
  if (g_strcmp0(property_name, "Id") == 0)
    return g_variant_new_string("p2p-chat");
  if (g_strcmp0(property_name, "Title") == 0)
    return g_variant_new_string("P2P-Chat");
  if (g_strcmp0(property_name, "Status") == 0)
    return g_variant_new_string("Active");
  if (g_strcmp0(property_name, "ItemIsMenu") == 0)
    return g_variant_new_boolean(FALSE);
  if (g_strcmp0(property_name, "IconName") == 0)
    return g_variant_new_string("mail-message-new");
  if (g_strcmp0(property_name, "Menu") == 0)
    return g_variant_new_object_path("/NO_DBUSMENU");
  return NULL;
}

static inline void p2p_tray_sni_on_watcher_ready(GObject* source, GAsyncResult* res,
                                                 gpointer user_data) {
  P2pTraySni* self = (P2pTraySni*)user_data;
  GError* error = NULL;
  GVariant* result = g_dbus_connection_call_finish(G_DBUS_CONNECTION(source), res, &error);
  if (result != NULL) {
    g_variant_unref(result);
    self->registered = TRUE;
  } else {
    g_warning("SNI RegisterStatusNotifierItem failed: %s", error->message);
    g_error_free(error);
    self->registered = FALSE;
  }
}

static inline void p2p_tray_sni_on_bus_acquired(GDBusConnection* connection,
                                                const gchar* name,
                                                gpointer user_data) {
  (void)name;
  P2pTraySni* self = (P2pTraySni*)user_data;
  self->bus = connection;
  static const GDBusInterfaceVTable vtable = {
      p2p_tray_sni_method_call,
      p2p_tray_sni_get_property,
      NULL,
      {0},
  };
  GError* error = NULL;
  GDBusNodeInfo* node = g_dbus_node_info_new_for_xml(kP2pSniXml, &error);
  if (node == NULL) {
    g_warning("SNI introspection parse failed: %s", error->message);
    g_error_free(error);
    return;
  }
  self->object_id = g_dbus_connection_register_object(
      connection, "/StatusNotifierItem", node->interfaces[0], &vtable, self,
      NULL, &error);
  g_dbus_node_info_unref(node);
  if (self->object_id == 0) {
    g_warning("SNI object registration failed: %s", error->message);
    g_error_free(error);
    return;
  }

  // Register with the watcher (KDE). The argument is our bus name.
  g_dbus_connection_call(connection, "org.kde.StatusNotifierWatcher",
                         "/StatusNotifierWatcher",
                         "org.kde.StatusNotifierWatcher",
                         "RegisterStatusNotifierItem",
                         g_variant_new("(s)", name), NULL,
                         G_DBUS_CALL_FLAGS_NONE, -1, NULL,
                         p2p_tray_sni_on_watcher_ready, self);
}

static inline void p2p_tray_sni_on_name_lost(GDBusConnection* connection,
                                             const gchar* name,
                                             gpointer user_data) {
  (void)connection;
  (void)name;
  P2pTraySni* self = (P2pTraySni*)user_data;
  self->registered = FALSE;
}

static inline void p2p_tray_sni_start(P2pTraySni* self,
                                      void (*on_activate)(gpointer),
                                      void (*on_context_menu)(gpointer),
                                      gpointer user_data) {
  self->on_activate = on_activate;
  self->on_context_menu = on_context_menu;
  self->user_data = user_data;
  self->bus_name = g_strdup_printf("org.kde.StatusNotifierItem-p2p_chat-%u-1",
                                   (guint)getpid());
  self->owner_id = g_bus_own_name(
      G_BUS_TYPE_SESSION, self->bus_name, G_BUS_NAME_OWNER_FLAGS_NONE,
      p2p_tray_sni_on_bus_acquired, NULL, p2p_tray_sni_on_name_lost, self,
      NULL);
}

static inline void p2p_tray_sni_stop(P2pTraySni* self) {
  if (self->object_id != 0 && self->bus != NULL) {
    g_dbus_connection_unregister_object(self->bus, self->object_id);
    self->object_id = 0;
  }
  if (self->owner_id != 0) {
    g_bus_unown_name(self->owner_id);
    self->owner_id = 0;
  }
  g_clear_pointer(&self->bus_name, g_free);
  self->bus = NULL;
  self->registered = FALSE;
}

#endif  // P2P_TRAY_SNI_H_
