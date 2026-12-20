#!/usr/bin/env python3
"""Re-apply the project's required clippy allowlist to FRB-generated Rust.

FRB regeneration rewrites src/frb_generated.rs and drops the extra clippy
allows this project requires. This script restores them idempotently.
"""

from pathlib import Path

path = Path("src/frb_generated.rs")
text = path.read_text()

anchor = "    mismatched_lifetime_syntaxes\n)]"
replacement = """    mismatched_lifetime_syntaxes,
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::restriction
)]"""

if anchor in text:
    path.write_text(text.replace(anchor, replacement, 1))
    print("normalized: added clippy allowlist")
elif "clippy::restriction" in text:
    print("normalized: clippy allowlist already present")
else:
    raise SystemExit("could not find frb allowlist anchor in src/frb_generated.rs")
