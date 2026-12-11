#ifndef P2P_TRAY_SNI_H_
#define P2P_TRAY_SNI_H_

// Minimal StatusNotifierItem (SNI) + DBusMenu tray for KDE/Wayland desktops.
// Uses GIO/DBus only (no libappindicator dependency). Provides left-click
// activate (toggle window) and a right-click menu (Show/Hide, Quit).
// Best-effort: if no StatusNotifierWatcher is present, registration fails and
// the caller can fall back to GtkStatusIcon.

#include <gio/gio.h>
#include <gtk/gtk.h>
#include <unistd.h>

typedef struct {
  GDBusConnection* bus;
  guint owner_id;
  guint item_object_id;
  guint menu_object_id;
  gchar* bus_name;
  gboolean registered;
  gboolean attention;
  void (*on_activate)(gpointer user_data);
  void (*on_quit)(gpointer user_data);
  gpointer user_data;
} P2pTraySni;

static inline void p2p_tray_sni_init(P2pTraySni* self) {
  self->bus = NULL;
  self->owner_id = 0;
  self->item_object_id = 0;
  self->menu_object_id = 0;
  self->bus_name = NULL;
  self->registered = FALSE;
  self->attention = FALSE;
  self->on_activate = NULL;
  self->on_quit = NULL;
  self->user_data = NULL;
}

static const guint8 kP2pTrayIconArgb[] = {
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,255,46,125,50,255,46,125,50,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,46,125,50,255,46,125,50,0,0,0,0,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,46,125,50,255,165,214,167,255,165,214,167,255,46,125,50,
    255,46,125,50,255,165,214,167,255,165,214,167,255,46,125,50,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,46,125,50,255,165,214,167,255,165,214,167,255,46,125,50,
    255,46,125,50,255,165,214,167,255,165,214,167,255,46,125,50,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,0,0,0,0,255,46,125,50,255,46,125,50,
    255,46,125,50,255,165,214,167,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,165,214,167,255,46,125,50,
    255,46,125,50,255,46,125,50,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    255,46,125,50,255,165,214,167,255,165,214,167,255,165,214,167,
    255,165,214,167,255,46,125,50,255,46,125,50,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    255,46,125,50,255,165,214,167,255,165,214,167,255,46,125,50,
    255,46,125,50,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    255,46,125,50,255,46,125,50,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
};

static const guint8 kP2pTrayIconAttentionArgb[] = {
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    255,229,57,53,255,229,57,53,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,255,46,125,50,255,46,125,50,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,229,57,53,255,229,57,53,0,0,0,0,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,165,214,167,255,165,214,167,
    255,229,57,53,255,229,57,53,255,229,57,53,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,165,214,167,255,229,57,53,255,229,57,53,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,46,125,50,255,165,214,167,255,165,214,167,255,46,125,50,
    255,46,125,50,255,165,214,167,255,165,214,167,255,46,125,50,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,46,125,50,255,165,214,167,255,165,214,167,255,46,125,50,
    255,46,125,50,255,165,214,167,255,165,214,167,255,46,125,50,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,46,125,50,255,46,125,50,255,46,125,50,255,46,125,50,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,255,46,125,50,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,46,125,50,0,0,0,0,
    0,0,0,0,0,0,0,0,255,46,125,50,255,46,125,50,
    255,46,125,50,255,165,214,167,255,165,214,167,255,165,214,167,
    255,165,214,167,255,165,214,167,255,165,214,167,255,46,125,50,
    255,46,125,50,255,46,125,50,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    255,46,125,50,255,165,214,167,255,165,214,167,255,165,214,167,
    255,165,214,167,255,46,125,50,255,46,125,50,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    255,46,125,50,255,165,214,167,255,165,214,167,255,46,125,50,
    255,46,125,50,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    255,46,125,50,255,46,125,50,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
};

static const gchar kP2pSniXml[] =
    "<node>"
    "  <interface name='org.kde.StatusNotifierItem'>"
    "    <method name='Activate'><arg type='i' name='x' direction='in'/><arg type='i' name='y' direction='in'/></method>"
    "    <method name='SecondaryActivate'><arg type='i' name='x' direction='in'/><arg type='i' name='y' direction='in'/></method>"
    "    <method name='ContextMenu'><arg type='i' name='x' direction='in'/><arg type='i' name='y' direction='in'/></method>"
    "    <method name='Scroll'><arg type='i' name='delta' direction='in'/><arg type='s' name='orientation' direction='in'/></method>"
    "    <property name='Category' type='s' access='read'/>"
    "    <property name='Id' type='s' access='read'/>"
    "    <property name='Title' type='s' access='read'/>"
    "    <property name='Status' type='s' access='read'/>"
    "    <property name='ItemIsMenu' type='b' access='read'/>"
    "    <property name='IconName' type='s' access='read'/>"
    "    <property name='IconPixmap' type='a(iiay)' access='read'/>"
    "    <property name='Menu' type='o' access='read'/>"
    "  </interface>"
    "</node>";

static const gchar kP2pDbusMenuXml[] =
    "<node>"
    "  <interface name='com.canonical.dbusmenu'>"
    "    <method name='GetLayout'>"
    "      <arg type='i' name='parentId' direction='in'/>"
    "      <arg type='i' name='recursionDepth' direction='in'/>"
    "      <arg type='as' name='propertyNames' direction='in'/>"
    "      <arg type='u' name='revision' direction='out'/>"
    "      <arg type='(ia{sv}av)' name='layout' direction='out'/>"
    "    </method>"
    "    <method name='GetGroupProperties'>"
    "      <arg type='ai' name='ids' direction='in'/>"
    "      <arg type='as' name='propertyNames' direction='in'/>"
    "      <arg type='a(ia{sv})' name='properties' direction='out'/>"
    "    </method>"
    "    <method name='GetProperty'>"
    "      <arg type='i' name='id' direction='in'/>"
    "      <arg type='s' name='name' direction='in'/>"
    "      <arg type='v' name='value' direction='out'/>"
    "    </method>"
    "    <method name='Event'>"
    "      <arg type='i' name='id' direction='in'/>"
    "      <arg type='s' name='eventId' direction='in'/>"
    "      <arg type='v' name='data' direction='in'/>"
    "      <arg type='u' name='timestamp' direction='in'/>"
    "    </method>"
    "    <method name='EventGroup'>"
    "      <arg type='a(isvu)' name='events' direction='in'/>"
    "      <arg type='ai' name='idErrors' direction='out'/>"
    "    </method>"
    "    <method name='AboutToShow'>"
    "      <arg type='i' name='id' direction='in'/>"
    "      <arg type='b' name='needUpdate' direction='out'/>"
    "    </method>"
    "    <property name='Version' type='u' access='read'/>"
    "    <property name='TextDirection' type='s' access='read'/>"
    "    <property name='Status' type='s' access='read'/>"
    "    <property name='IconThemePath' type='as' access='read'/>"
    "  </interface>"
    "</node>";

static inline void p2p_tray_sni_item_method_call(
    GDBusConnection* connection, const gchar* sender, const gchar* object_path,
    const gchar* interface_name, const gchar* method_name, GVariant* parameters,
    GDBusMethodInvocation* invocation, gpointer user_data) {
  (void)connection; (void)sender; (void)object_path; (void)interface_name; (void)parameters;
  P2pTraySni* self = (P2pTraySni*)user_data;
  if (g_strcmp0(method_name, "Activate") == 0 ||
      g_strcmp0(method_name, "SecondaryActivate") == 0 ||
      g_strcmp0(method_name, "ContextMenu") == 0) {
    if (self->on_activate != NULL) self->on_activate(self->user_data);
    g_dbus_method_invocation_return_value(invocation, NULL);
    return;
  }
  if (g_strcmp0(method_name, "Scroll") == 0) {
    g_dbus_method_invocation_return_value(invocation, NULL);
    return;
  }
  g_dbus_method_invocation_return_error_literal(invocation, G_DBUS_ERROR,
                                                G_DBUS_ERROR_UNKNOWN_METHOD,
                                                "Unknown method");
}

static inline GVariant* p2p_tray_sni_item_get_property(
    GDBusConnection* connection, const gchar* sender, const gchar* object_path,
    const gchar* interface_name, const gchar* property_name, GError** error,
    gpointer user_data) {
  (void)connection; (void)sender; (void)object_path; (void)interface_name; (void)error;
  P2pTraySni* self = (P2pTraySni*)user_data;
  if (g_strcmp0(property_name, "Category") == 0) return g_variant_new_string("Communications");
  if (g_strcmp0(property_name, "Id") == 0) return g_variant_new_string("p2p-chat");
  if (g_strcmp0(property_name, "Title") == 0) return g_variant_new_string("P2P-Chat");
  if (g_strcmp0(property_name, "Status") == 0) return g_variant_new_string(self->attention ? "NeedsAttention" : "Active");
  if (g_strcmp0(property_name, "ItemIsMenu") == 0) return g_variant_new_boolean(FALSE);
  if (g_strcmp0(property_name, "IconName") == 0) return g_variant_new_string(self->attention ? "mail-unread" : "internet-chat");
  if (g_strcmp0(property_name, "IconPixmap") == 0) {
    const guint8* argb = self->attention ? kP2pTrayIconAttentionArgb : kP2pTrayIconArgb;
    GVariantBuilder pixmaps;
    g_variant_builder_init(&pixmaps, G_VARIANT_TYPE("a(iiay)"));
    GVariantBuilder bytes;
    g_variant_builder_init(&bytes, G_VARIANT_TYPE("ay"));
    for (gsize i = 0; i < sizeof(kP2pTrayIconArgb); i++) {
      g_variant_builder_add(&bytes, "y", argb[i]);
    }
    g_variant_builder_add(&pixmaps, "(iiay)", (gint32)16, (gint32)16, &bytes);
    return g_variant_builder_end(&pixmaps);
  }
  if (g_strcmp0(property_name, "Menu") == 0) return g_variant_new_object_path("/MenuBar");
  return NULL;
}

static inline void p2p_tray_sni_menu_append_props(GVariantBuilder* props,
                                                  const gchar* label,
                                                  const gchar* type,
                                                  gboolean enabled) {
  g_variant_builder_add(props, "{sv}", "label", g_variant_new_string(label));
  g_variant_builder_add(props, "{sv}", "enabled", g_variant_new_boolean(enabled));
  g_variant_builder_add(props, "{sv}", "visible", g_variant_new_boolean(TRUE));
  if (type != NULL) {
    g_variant_builder_add(props, "{sv}", "type", g_variant_new_string(type));
  }
}

static inline GVariant* p2p_tray_sni_menu_layout(P2pTraySni* self) {
  (void)self;
  // Root item
  GVariantBuilder root_props;
  g_variant_builder_init(&root_props, G_VARIANT_TYPE("a{sv}"));
  g_variant_builder_add(&root_props, "{sv}", "children-display",
                        g_variant_new_string("submenu"));

  // Item 1: Show/Hide
  GVariantBuilder p1;
  g_variant_builder_init(&p1, G_VARIANT_TYPE("a{sv}"));
  p2p_tray_sni_menu_append_props(&p1, "Show/Hide Window", NULL, TRUE);
  GVariant* item1 = g_variant_new("(ia{sv}av)", 1, &p1, NULL);

  // Item 2: separator
  GVariantBuilder p2;
  g_variant_builder_init(&p2, G_VARIANT_TYPE("a{sv}"));
  p2p_tray_sni_menu_append_props(&p2, "", "separator", TRUE);
  GVariant* item2 = g_variant_new("(ia{sv}av)", 2, &p2, NULL);

  // Item 3: Quit
  GVariantBuilder p3;
  g_variant_builder_init(&p3, G_VARIANT_TYPE("a{sv}"));
  p2p_tray_sni_menu_append_props(&p3, "Quit", NULL, TRUE);
  GVariant* item3 = g_variant_new("(ia{sv}av)", 3, &p3, NULL);

  GVariantBuilder children;
  g_variant_builder_init(&children, G_VARIANT_TYPE("av"));
  g_variant_builder_add(&children, "v", item1);
  g_variant_builder_add(&children, "v", item2);
  g_variant_builder_add(&children, "v", item3);

  return g_variant_new("(ia{sv}av)", 0, &root_props, &children);
}

static inline void p2p_tray_sni_menu_method_call(
    GDBusConnection* connection, const gchar* sender, const gchar* object_path,
    const gchar* interface_name, const gchar* method_name, GVariant* parameters,
    GDBusMethodInvocation* invocation, gpointer user_data) {
  (void)connection; (void)sender; (void)object_path; (void)interface_name;
  P2pTraySni* self = (P2pTraySni*)user_data;

  if (g_strcmp0(method_name, "GetLayout") == 0) {
    gint32 parent = 0;
    gint32 depth = 0;
    g_variant_get(parameters, "(iias)", &parent, &depth, NULL);
    (void)parent; (void)depth;
    GVariant* layout = p2p_tray_sni_menu_layout(self);
    g_dbus_method_invocation_return_value(invocation,
                                          g_variant_new("(u@(ia{sv}av))", (guint32)1, layout));
    return;
  }
  if (g_strcmp0(method_name, "GetGroupProperties") == 0) {
    // Return empty; GetLayout provides what KDE needs.
    GVariantBuilder builder;
    g_variant_builder_init(&builder, G_VARIANT_TYPE("a(ia{sv})"));
    g_dbus_method_invocation_return_value(invocation, g_variant_new("(a(ia{sv}))", &builder));
    return;
  }
  if (g_strcmp0(method_name, "GetProperty") == 0) {
    gint32 id = 0;
    const gchar* name = NULL;
    g_variant_get(parameters, "(i&s)", &id, &name);
    GVariant* value = NULL;
    if (id == 1 && g_strcmp0(name, "label") == 0) value = g_variant_new_string("Show/Hide Window");
    else if (id == 3 && g_strcmp0(name, "label") == 0) value = g_variant_new_string("Quit");
    else if (g_strcmp0(name, "enabled") == 0 || g_strcmp0(name, "visible") == 0) value = g_variant_new_boolean(TRUE);
    else value = g_variant_new_string("");
    g_dbus_method_invocation_return_value(invocation, g_variant_new("(v)", value));
    return;
  }
  if (g_strcmp0(method_name, "Event") == 0) {
    gint32 id = 0;
    const gchar* event_id = NULL;
    g_variant_get(parameters, "(i&svu)", &id, &event_id, NULL, NULL);
    if (g_strcmp0(event_id, "clicked") == 0) {
      if (id == 1 && self->on_activate != NULL) self->on_activate(self->user_data);
      if (id == 3 && self->on_quit != NULL) self->on_quit(self->user_data);
    }
    g_dbus_method_invocation_return_value(invocation, NULL);
    return;
  }
  if (g_strcmp0(method_name, "EventGroup") == 0) {
    GVariantBuilder builder;
    g_variant_builder_init(&builder, G_VARIANT_TYPE("ai"));
    g_dbus_method_invocation_return_value(invocation, g_variant_new("(ai)", &builder));
    return;
  }
  if (g_strcmp0(method_name, "AboutToShow") == 0) {
    g_dbus_method_invocation_return_value(invocation, g_variant_new("(b)", FALSE));
    return;
  }
  g_dbus_method_invocation_return_error_literal(invocation, G_DBUS_ERROR,
                                                G_DBUS_ERROR_UNKNOWN_METHOD,
                                                "Unknown method");
}

static inline GVariant* p2p_tray_sni_menu_get_property(
    GDBusConnection* connection, const gchar* sender, const gchar* object_path,
    const gchar* interface_name, const gchar* property_name, GError** error,
    gpointer user_data) {
  (void)connection; (void)sender; (void)object_path; (void)interface_name; (void)error; (void)user_data;
  if (g_strcmp0(property_name, "Version") == 0) return g_variant_new_uint32(3);
  if (g_strcmp0(property_name, "TextDirection") == 0) return g_variant_new_string("ltr");
  if (g_strcmp0(property_name, "Status") == 0) return g_variant_new_string("normal");
  if (g_strcmp0(property_name, "IconThemePath") == 0) {
    GVariantBuilder b;
    g_variant_builder_init(&b, G_VARIANT_TYPE("as"));
    return g_variant_builder_end(&b);
  }
  return NULL;
}

static inline void p2p_tray_sni_set_attention(P2pTraySni* self, gboolean attention) {
  if (self->attention == attention) return;
  self->attention = attention;
  if (self->bus == NULL || self->item_object_id == 0) return;
  g_dbus_connection_emit_signal(self->bus, NULL, "/StatusNotifierItem",
                                "org.kde.StatusNotifierItem", "NewIcon", NULL, NULL);
  g_dbus_connection_emit_signal(self->bus, NULL, "/StatusNotifierItem",
                                "org.kde.StatusNotifierItem", "NewStatus",
                                g_variant_new("(s)", attention ? "NeedsAttention" : "Active"), NULL);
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
  static const GDBusInterfaceVTable item_vtable = {
      p2p_tray_sni_item_method_call, p2p_tray_sni_item_get_property, NULL, {0}};
  static const GDBusInterfaceVTable menu_vtable = {
      p2p_tray_sni_menu_method_call, p2p_tray_sni_menu_get_property, NULL, {0}};
  GError* error = NULL;

  GDBusNodeInfo* item_node = g_dbus_node_info_new_for_xml(kP2pSniXml, &error);
  if (item_node == NULL) { g_warning("SNI parse failed: %s", error->message); g_error_free(error); return; }
  self->item_object_id = g_dbus_connection_register_object(
      connection, "/StatusNotifierItem", item_node->interfaces[0], &item_vtable, self, NULL, &error);
  g_dbus_node_info_unref(item_node);
  if (self->item_object_id == 0) { g_warning("SNI item reg failed: %s", error->message); g_error_free(error); return; }

  GDBusNodeInfo* menu_node = g_dbus_node_info_new_for_xml(kP2pDbusMenuXml, &error);
  if (menu_node == NULL) { g_warning("DBusMenu parse failed: %s", error->message); g_error_free(error); return; }
  self->menu_object_id = g_dbus_connection_register_object(
      connection, "/MenuBar", menu_node->interfaces[0], &menu_vtable, self, NULL, &error);
  g_dbus_node_info_unref(menu_node);
  if (self->menu_object_id == 0) { g_warning("DBusMenu reg failed: %s", error->message); g_error_free(error); return; }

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
  (void)connection; (void)name;
  ((P2pTraySni*)user_data)->registered = FALSE;
}

static inline void p2p_tray_sni_start(P2pTraySni* self,
                                      void (*on_activate)(gpointer),
                                      void (*on_quit)(gpointer),
                                      gpointer user_data) {
  self->on_activate = on_activate;
  self->on_quit = on_quit;
  self->user_data = user_data;
  self->bus_name = g_strdup_printf("org.kde.StatusNotifierItem-p2p_chat-%u-1", (guint)getpid());
  self->owner_id = g_bus_own_name(G_BUS_TYPE_SESSION, self->bus_name,
                                  G_BUS_NAME_OWNER_FLAGS_NONE,
                                  p2p_tray_sni_on_bus_acquired, NULL,
                                  p2p_tray_sni_on_name_lost, self, NULL);
}

static inline void p2p_tray_sni_stop(P2pTraySni* self) {
  if (self->item_object_id != 0 && self->bus != NULL) {
    g_dbus_connection_unregister_object(self->bus, self->item_object_id);
    self->item_object_id = 0;
  }
  if (self->menu_object_id != 0 && self->bus != NULL) {
    g_dbus_connection_unregister_object(self->bus, self->menu_object_id);
    self->menu_object_id = 0;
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
