#!/usr/bin/env python3
"""Re-apply the project's required post-codegen normalization.

Two classes of drift come back with every `flutter_rust_bridge_codegen
generate`:

1. `src/frb_generated.rs` loses the extra clippy allowlist this project
   requires (restriction/pedantic lint sets).
2. The generated Dart files lose the blank line the active dart formatter
   puts between the relative-import group and the package import (and,
   in `frb_generated.io/web.dart`, before the `dart:` group). The
   formatter inserts it but never removes it, so re-adding it here makes
   the committed tree match `codegen && dart format` on any toolchain.
"""

from pathlib import Path
import re

REPO = Path(__file__).resolve().parent.parent

# ── 1. Rust allowlist ────────────────────────────────────────────────────

frb = REPO / "src" / "frb_generated.rs"
text = frb.read_text()

anchor = "    mismatched_lifetime_syntaxes\n)]"
replacement = """    mismatched_lifetime_syntaxes,
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::restriction
)]"""

if anchor in text:
    frb.write_text(text.replace(anchor, replacement, 1))
    print("normalized: added clippy allowlist")
elif "clippy::restriction" in text:
    print("normalized: clippy allowlist already present")
else:
    raise SystemExit("could not find frb allowlist anchor in src/frb_generated.rs")

# ── 2. Dart import-group blank lines ─────────────────────────────────────

FRB_IMPORT = "import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';"

# Any non-package import (relative or same-directory) directly before the
# frb package import: separate the groups with one blank line.
frb_import_rule = re.compile(
    r"(import '(?!package:)[^']*';\n)(import 'package:flutter_rust_bridge/"
    r"flutter_rust_bridge_for_generated\.dart';)"
)

# In the entrypoint files a `dart:` import group follows the relative module
# imports; the formatter separates those groups too.
dart_group_rule = re.compile(r"(import '(?!dart:)[^']*';\n)(import 'dart:[^']*';)")

changed = 0
for dart_file in (REPO / "apps" / "flutter_app" / "lib" / "src" / "rust").rglob("*.dart"):
    source = dart_file.read_text()
    updated = frb_import_rule.sub(r"\1\n\2", source)
    updated = dart_group_rule.sub(r"\1\n\2", updated)
    if updated != source:
        dart_file.write_text(updated)
        changed += 1

print(f"normalized: dart import groups ({changed} file(s) adjusted)")
