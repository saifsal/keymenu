# keymenu

Suckless-inspired Rust `passmenu` alternative: native KDBX unlock via dmenu, libX11 clipboard. No long-running daemon, no async runtime, no GUI toolkit, no KeePassXC.

## Build

Rust is pinned with [mise](https://mise.jdx.dev/) (`mise.toml`). System libs: **libX11**, **pkg-config**, and **dmenu** on `PATH`. Build and install use a suckless-style `Makefile` / `config.mk`.

```bash
# Arch
pacman -S --needed libx11 pkgconf dmenu

# Debian/Ubuntu
sudo apt install libx11-dev pkg-config dmenu

mise trust
mise install
make          # -> target/release/keymenu
sudo make install
```

`make install` installs the binary to `${PREFIX}/bin` and the man page to `${MANPREFIX}/man1` (defaults `/usr/local`). Override with e.g. `PREFIX=/usr make install`. `make uninstall` removes both. `make clean` / `make dist` match the usual suckless targets.

Quality targets: `make fmt`, `make clippy`, `make test`, and `make check` (fmt + clippy + test).

Day-to-day iteration: `cargo build` (debug, incremental). Release builds use thin LTO so dependency crates stay cacheable across rebuilds; `make install` strips the installed binary. Avoid `make clean` unless you need a full rebuild.

Edit `config.mk` for `VERSION`, `PREFIX`, `MANPREFIX`, or `CARGO`.

The binary dynamically links **system** `libX11` (via pkg-config). Rust `std` stays statically linked - do **not** pass `-C prefer-dynamic` for normal installs.

```bash
ldd target/release/keymenu | grep -E 'libX11|libstd'
# expect: libX11.so.6; no libstd-*.so
```

## Runtime dependencies

| Need | Notes |
|------|--------|
| `dmenu` on `PATH` | Selection + password prompt (prefer a build with `-P`) |
| `libX11.so.6` | Clipboard ownership |
| X11 display | Interactive unlock / copy |

## Usage

```text
keymenu [OPTIONS]
keymenu --db PATH [OPTIONS]
KEYMENU_DB=PATH keymenu [OPTIONS]

Options:
  --db PATH                  Path to the database (default:
                             $XDG_CONFIG_HOME/keymenu/database.kdbx
                             or ~/.config/keymenu/database.kdbx if XDG unset;
                             or KEYMENU_DB)
  --keyfile PATH             Path to the keyfile (default:
                             $XDG_CONFIG_HOME/keymenu/keyfile.keyx
                             or ~/.config/keymenu/keyfile.keyx if XDG unset,
                             when that file exists; or KEYMENU_KEYFILE)
  --ttl SECS                 Clipboard TTL 1..86400 (default 45; KEYMENU_CLIPBOARD_TTL)
  --dmenu CMD                dmenu executable (default: dmenu; KEYMENU_DMENU)
  --password-flag FLAG       Password flag (default: auto-detect -P / [-bfiPv];
                             KEYMENU_DMENU_PASSWORD_FLAG)
  --visible-password         Allow unmasked password entry if no -P mode
  --force-password           Always prompt for a master password, even with a keyfile
  -h, --help                 Show help
```

Flow:

1. Unlock: with a keyfile, skip the master-password prompt unless `--force-password`. Otherwise prompt via dmenu (`-P` when detected or configured). Without a password mode, keymenu **refuses** unless `--visible-password`.
2. Show entry list with `+ Add entry` plus **group-aware** paths (`Work/VPN`); selections are index-based (`N label`). Duplicate titles append `(username)`. Recycle-bin entries are hidden.
3. **Add** -> prompt title / username / password (Escape cancels), then save.
4. For an entry, **always** show an action menu (index-based) with the **username as the dmenu prompt**:
   `Password` | `OTP` (if present) | `Field: ...` | `Attachments...` | `Edit` | `Delete`.
5. Password/OTP/custom field -> extract secret, drop the unlocked DB, then fork a short-lived child that owns X11 `CLIPBOARD` until TTL (default 45s) so the main process exits immediately. If another client steals the selection, keymenu does **not** clear it.
6. Attachments -> pick a file, then a save path (`file_name` only for the default); create 0600 / confirm overwrite.
7. Edit -> prompt shows current value; Escape=cancel, empty Enter=keep; type `-` alone to clear a non-empty field. Uses KeePass history tracking.
8. Delete -> recycle bin when enabled; otherwise `track_changes().remove()` with `deleted_objects`.

See also `man/keymenu.1`.

## Saving / backups

Writes use the `keepass` crate's experimental **`save_kdbx4`**. **Backup your vault before editing.**

- Saves are atomic: `canonicalize` (write through symlinks), `create_new` temp with random suffix + preserved mode (else 0600), `sync_all`, rename, fsync parent dir.
- Refuses to save if the file's mtime/size changed since unlock.
- KDBX3 -> KDBX4 asks for confirmation in dmenu (not silent). KDB/KDB2 writes are refused.
- The XML is rebuilt on save; unparsed / exotic fields may be lost.

## Smoke fixture (no display)

`tests/fixtures/smoke.kdbx` is a small password-only vault (`testpass`) for unlock/list unit tests that do not need X11 or dmenu:

```bash
cargo test
```

Interactive clipboard copy still requires a display and dmenu.

## Threat notes (short)

- Unlocked secrets live in process memory until exit; `zeroize` reduces residue for owned buffers; `PR_SET_DUMPABLE=0` and `RLIMIT_CORE=0` at startup.
- Any X11 client can read `CLIPBOARD` while we own it; TTL limits the window. Clipboard managers may keep a copy past TTL.
- Without dmenu `-P` (and without `--visible-password`), password prompts are refused.

## License

GPL-3.0-or-later (see `LICENSE`). Dependencies include MIT crates (`keepass`, `x11`, `zeroize`).
