//! Post-select action menu (always shown).

use keepass::db::EntryId;
use keepass::{Database, DatabaseKey};

use crate::config::Config;
use crate::dmenu;
use crate::fields::{self, ACTION_ATTACHMENTS, ACTION_OTP};
use crate::mutate::{self, FileSnapshot};
use crate::secret::{self, SecretString};

pub const ACTION_PASSWORD: &str = "Password";
pub const ACTION_EDIT: &str = "Edit";
pub const ACTION_DELETE: &str = "Delete";

/// Outcome that lets the caller drop `db`/`key` before a long clipboard hold.
pub enum AfterAction {
    Done,
    Clipboard(SecretString),
}

/// Build the action list for an entry (OTP / custom fields / attachments when present).
pub fn actions_for_entry(entry: &keepass::db::EntryRef<'_>) -> Vec<String> {
    let mut actions = vec![ACTION_PASSWORD.into()];
    if fields::has_otp(entry) {
        actions.push(ACTION_OTP.into());
    }
    for name in fields::custom_field_names(entry) {
        // Prefix so custom fields cannot collide with built-in action names in display;
        // selection is still index-based.
        actions.push(format!("Field: {name}"));
    }
    if fields::has_attachments(entry) {
        actions.push(ACTION_ATTACHMENTS.into());
    }
    actions.push(ACTION_EDIT.into());
    actions.push(ACTION_DELETE.into());
    actions
}

/// dmenu prompt for the action menu: show the username so Password is chosen in context.
fn action_prompt(entry: &keepass::db::EntryRef<'_>) -> String {
    let user = crate::dbview::sanitize_label(entry.get_username().unwrap_or(""));
    if user.is_empty() {
        "(no user)".into()
    } else {
        user
    }
}

/// Run the always-on action menu for a selected entry.
pub fn run_for_entry(
    db: &mut Database,
    entry_id: EntryId,
    cfg: &Config,
    key: DatabaseKey,
    snapshot: &FileSnapshot,
) -> Result<AfterAction, String> {
    let (actions, prompt) = {
        let entry = db
            .entry(entry_id)
            .ok_or_else(|| "selected entry no longer exists".to_string())?;
        (actions_for_entry(&entry), action_prompt(&entry))
    };

    let idx = dmenu::select_index(&cfg.dmenu_bin, &prompt, &actions)?
        .ok_or_else(|| "no action selected".to_string())?;
    let choice = actions
        .get(idx)
        .ok_or_else(|| "invalid action index".to_string())?;

    match choice.as_str() {
        ACTION_EDIT => {
            mutate::edit_entry(
                db,
                entry_id,
                &cfg.dmenu_bin,
                &cfg.password_mode,
                snapshot,
                key,
            )?;
            Ok(AfterAction::Done)
        }
        ACTION_DELETE => {
            mutate::delete_entry(db, entry_id, &cfg.dmenu_bin, snapshot, key)?;
            Ok(AfterAction::Done)
        }
        ACTION_ATTACHMENTS => {
            let entry = db
                .entry(entry_id)
                .ok_or_else(|| "selected entry no longer exists".to_string())?;
            fields::save_attachment(&entry, &cfg.dmenu_bin)?;
            Ok(AfterAction::Done)
        }
        ACTION_PASSWORD => {
            let entry = db
                .entry(entry_id)
                .ok_or_else(|| "selected entry no longer exists".to_string())?;
            let pw = entry
                .get_password()
                .ok_or_else(|| "entry has no password".to_string())?;
            Ok(AfterAction::Clipboard(secret::owned(pw)))
        }
        ACTION_OTP => {
            let entry = db
                .entry(entry_id)
                .ok_or_else(|| "selected entry no longer exists".to_string())?;
            Ok(AfterAction::Clipboard(fields::otp_code(&entry)?))
        }
        other if other.starts_with("Field: ") => {
            let name = &other["Field: ".len()..];
            let entry = db
                .entry(entry_id)
                .ok_or_else(|| "selected entry no longer exists".to_string())?;
            Ok(AfterAction::Clipboard(fields::copy_field_value(
                &entry, name,
            )?))
        }
        other => Err(format!("unknown action: {other}")),
    }
}
