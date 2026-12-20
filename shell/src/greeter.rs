//! The AetherOS sign-in screen for an installed system.
#![cfg_attr(not(unix), allow(dead_code))]
//!
//! greetd runs it as its greeter (`aether-shell --greeter` inside cage). It
//! lists the people who can sign in, asks for the password and hands the
//! answer to greetd over greetd's own socket protocol. greetd checks the
//! password through PAM and starts the Aether session; this screen never
//! checks a password itself and never keeps one after it is sent.
//!
//! Protocol (greetd IPC): each message is a 32-bit length in native byte
//! order followed by that many bytes of JSON.

use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Stroke, Vec2};
use serde_json::{json, Value};
use std::io::{Read, Write};

/// What greetd answered.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Success,
    /// greetd wants an answer: `secret` is true for a password.
    Ask { secret: bool, text: String },
    /// A message to show, then answer with nothing.
    Info { error: bool, text: String },
    /// The password was wrong (`auth`) or something else failed.
    Error { auth: bool, text: String },
}

pub fn encode(message: &Value) -> Vec<u8> {
    let body = message.to_string().into_bytes();
    let mut out = (body.len() as u32).to_ne_bytes().to_vec();
    out.extend_from_slice(&body);
    out
}

pub fn parse_reply(value: &Value) -> Reply {
    match value.get("type").and_then(Value::as_str) {
        Some("success") => Reply::Success,
        Some("auth_message") => {
            let text = value.get("auth_message").and_then(Value::as_str).unwrap_or("").to_string();
            match value.get("auth_message_type").and_then(Value::as_str) {
                Some("secret") => Reply::Ask { secret: true, text },
                Some("visible") => Reply::Ask { secret: false, text },
                Some("error") => Reply::Info { error: true, text },
                _ => Reply::Info { error: false, text },
            }
        }
        _ => Reply::Error {
            auth: value.get("error_type").and_then(Value::as_str) == Some("auth_error"),
            text: value.get("description").and_then(Value::as_str).unwrap_or("Sign-in failed").to_string(),
        },
    }
}

/// One request and its reply, over any byte stream.
pub fn exchange<S: Read + Write>(stream: &mut S, message: &Value) -> Result<Reply, String> {
    stream.write_all(&encode(message)).map_err(|e| e.to_string())?;
    let mut len = [0u8; 4];
    stream.read_exact(&mut len).map_err(|e| e.to_string())?;
    let len = u32::from_ne_bytes(len) as usize;
    if len > 1 << 20 {
        return Err("The sign-in service sent an oversized reply".into());
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body).map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    Ok(parse_reply(&value))
}

/// Sign `user` in with `password` and start `cmd`. Returns Ok when greetd
/// has accepted the session; the greeter then exits and greetd starts it.
pub fn sign_in<S: Read + Write>(stream: &mut S, user: &str, password: &str, cmd: &[&str]) -> Result<(), String> {
    let mut reply = exchange(stream, &json!({"type": "create_session", "username": user}))?;
    let mut answered = false;
    loop {
        match reply {
            Reply::Success => break,
            Reply::Ask { secret, .. } => {
                // Only one password per attempt: a second secret prompt means
                // PAM wants something this screen does not ask for.
                if answered && secret {
                    let _ = exchange(stream, &json!({"type": "cancel_session"}));
                    return Err("The password did not match this account.".into());
                }
                answered = answered || secret;
                let response = if secret { password } else { user };
                reply = exchange(stream, &json!({"type": "post_auth_message_response", "response": response}))?;
            }
            Reply::Info { .. } => {
                reply = exchange(stream, &json!({"type": "post_auth_message_response", "response": Value::Null}))?;
            }
            Reply::Error { auth, text } => {
                let _ = exchange(stream, &json!({"type": "cancel_session"}));
                return Err(if auth { "The password did not match this account.".into() } else { text });
            }
        }
    }
    match exchange(stream, &json!({"type": "start_session", "cmd": cmd, "env": []}))? {
        Reply::Success => Ok(()),
        Reply::Error { text, .. } => {
            let _ = exchange(stream, &json!({"type": "cancel_session"}));
            Err(text)
        }
        other => Err(format!("Unexpected answer from the sign-in service: {other:?}")),
    }
}

/// People who can sign in: accounts with a login shell and a uid from 1000.
pub fn accounts_from_passwd(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() < 7 {
            continue;
        }
        let uid: u32 = fields[2].parse().unwrap_or(0);
        let shell = fields[6];
        if !(1000..60000).contains(&uid) || shell.ends_with("nologin") || shell.ends_with("false") {
            continue;
        }
        let real = fields[4].split(',').next().unwrap_or("").trim();
        out.push((fields[0].to_string(), if real.is_empty() { fields[0].to_string() } else { real.to_string() }));
    }
    out
}

#[cfg(unix)]
fn sign_in_now(user: &str, password: &str) -> Result<(), String> {
    let path = std::env::var("GREETD_SOCK").map_err(|_| "The sign-in service is not running.".to_string())?;
    let mut stream = std::os::unix::net::UnixStream::connect(path).map_err(|e| format!("Could not reach the sign-in service: {e}"))?;
    sign_in(&mut stream, user, password, &["/usr/bin/aether-session"])
}

#[cfg(not(unix))]
fn sign_in_now(_user: &str, _password: &str) -> Result<(), String> {
    Err("Signing in works on AetherOS only.".into())
}

pub struct Greeter {
    theme: Theme,
    focus: Focus,
    accounts: Vec<(String, String)>,
    user: String,
    password: String,
    error: Option<String>,
    focus_password: bool,
    busy: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
}

impl Greeter {
    pub fn new(cc: &eframe::CreationContext<'_>, theme: Theme) -> Self {
        crate::fonts::install(&cc.egui_ctx, &theme.doc.fonts);
        cc.egui_ctx.enable_accesskit();
        let accounts = accounts_from_passwd(&std::fs::read_to_string("/etc/passwd").unwrap_or_default());
        let user = accounts.first().map(|(name, _)| name.clone()).unwrap_or_default();
        Self { theme, focus: Focus::default(), accounts, user, password: String::new(), error: None, focus_password: true, busy: None }
    }

    fn power(&mut self, verb: &str) {
        let ok = std::process::Command::new("systemctl").arg(verb).status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            self.error = Some(format!("This computer could not {}.", if verb == "reboot" { "restart" } else { "shut down" }));
        }
    }
}

impl eframe::App for Greeter {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(rx) = &self.busy {
            if let Ok(result) = rx.try_recv() {
                self.busy = None;
                match result {
                    // greetd starts the session once the greeter is gone.
                    Ok(()) => {
                        // Tells the greeter wrapper this run signed someone
                        // in, so a quick exit is not taken for a crash.
                        if let Some(marker) = std::env::var_os("AETHER_GREETER_OK") {
                            let _ = std::fs::write(marker, b"ok");
                        }
                        std::process::exit(0)
                    }
                    Err(why) => {
                        self.error = Some(why);
                        self.focus_password = true;
                    }
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        let theme = &self.theme.clone();
        let ty = &Type::new(self.theme.typ());
        egui::CentralPanel::default().frame(egui::Frame::none().fill(theme.colors.surface(0))).show(ctx, |ui| {
            self.focus.begin();
            let screen = ui.max_rect();
            let painter = ui.painter().clone();
            // The same violet glow as the boot menu.
            painter.circle_filled(Pos2::new(screen.center().x, screen.top() - screen.height() * 0.2), screen.width() * 0.6, theme.colors.accent().gamma_multiply(0.06));
            let now = chrono::Local::now();
            painter.text(Pos2::new(screen.center().x, screen.top() + screen.height() * 0.2), Align2::CENTER_CENTER, now.format("%H:%M").to_string(), ty.regular(72.0), theme.colors.text_primary());
            painter.text(Pos2::new(screen.center().x, screen.top() + screen.height() * 0.2 + 56.0), Align2::CENTER_CENTER, now.format("%A, %-d %B").to_string(), ty.regular(ty.body), theme.colors.text_secondary());

            let card = Rect::from_center_size(Pos2::new(screen.center().x, screen.center().y + 70.0), Vec2::new(360.0_f32.min(screen.width() - 32.0), 250.0));
            let radius = theme.radii().component("card");
            painter.rect_filled(card, radius, theme.colors.surface(1));
            painter.rect_stroke(card, radius, Stroke::new(1.0_f32, theme.colors.border_subtle()));
            let left = card.left() + 24.0;
            let width = card.width() - 48.0;
            let mut y = card.top() + 22.0;

            if self.accounts.len() > 1 {
                // A row of names to pick from.
                let mut x = left;
                for (name, real) in self.accounts.clone() {
                    let w = (ty.body * 0.6 * real.chars().count() as f32 + 28.0).min(width);
                    if x + w > left + width {
                        break;
                    }
                    let chip = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 30.0));
                    let kind = if name == self.user { widgets::ButtonKind::Primary } else { widgets::ButtonKind::Secondary };
                    let resp = widgets::button_in(ui, theme, ty, &mut self.focus, chip, &real, kind);
                    if widgets::activated(ctx, &resp, self.focus.ring == Some(chip)) {
                        self.user = name.clone();
                        self.error = None;
                        self.focus_password = true;
                    }
                    x += w + 8.0;
                }
                y += 44.0;
            } else {
                let real = self.accounts.first().map(|(_, real)| real.clone()).unwrap_or_else(|| "No account found".into());
                painter.text(Pos2::new(left, y + 4.0), Align2::LEFT_TOP, real, ty.semibold(ty.heading), theme.colors.text_primary());
                y += 44.0;
            }
            if self.accounts.is_empty() {
                painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Name", ty.medium(ty.meta), theme.colors.text_secondary());
                let name_field = Rect::from_min_size(Pos2::new(left, y + 20.0), Vec2::new(width, 36.0));
                painter.rect_filled(name_field, theme.radii().component("control"), theme.colors.surface(2));
                ui.put(name_field.shrink2(Vec2::new(10.0, 6.0)), egui::TextEdit::singleline(&mut self.user).font(ty.regular(ty.body)).text_color(theme.colors.text_primary()).frame(false));
                y += 62.0;
            }

            painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Password", ty.medium(ty.meta), theme.colors.text_secondary());
            let field = Rect::from_min_size(Pos2::new(left, y + 20.0), Vec2::new(width, 38.0));
            painter.rect_filled(field, theme.radii().component("control"), theme.colors.surface(2));
            painter.rect_stroke(field, theme.radii().component("control"), Stroke::new(1.0_f32, theme.colors.border_subtle()));
            let edit = ui.put(
                field.shrink2(Vec2::new(10.0, 6.0)),
                egui::TextEdit::singleline(&mut self.password)
                    .id(egui::Id::new("greeter-password"))
                    .password(true)
                    .hint_text("Password")
                    .font(ty.regular(ty.body))
                    .text_color(theme.colors.text_primary())
                    .frame(false),
            );
            if self.focus_password {
                edit.request_focus();
                self.focus_password = false;
            }
            if edit.changed() {
                self.error = None;
            }
            y += 70.0;
            if let Some(error) = &self.error {
                painter.text(Pos2::new(left, y - 6.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, error, ty.regular(ty.caption), width), ty.regular(ty.caption), theme.colors.danger());
            }
            let sign = Rect::from_min_size(Pos2::new(left, card.bottom() - 24.0 - 40.0), Vec2::new(width, 40.0));
            let label = if self.busy.is_some() { "Signing in…" } else { "Sign in" };
            let resp = widgets::button_in(ui, theme, ty, &mut self.focus, sign, label, widgets::ButtonKind::Primary);
            let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
            if (widgets::activated(ctx, &resp, self.focus.ring == Some(sign)) || enter) && self.busy.is_none() {
                if self.password.is_empty() {
                    self.error = Some("Enter your password.".into());
                } else if self.user.trim().is_empty() {
                    self.error = Some("Enter your name.".into());
                } else {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let user = self.user.trim().to_string();
                    let password = std::mem::take(&mut self.password);
                    let repaint = ctx.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(sign_in_now(&user, &password));
                        repaint.request_repaint();
                    });
                    self.busy = Some(rx);
                }
            }

            // Restart and shut down, bottom right.
            let shut = Rect::from_min_size(Pos2::new(screen.right() - 24.0 - 120.0, screen.bottom() - 24.0 - 36.0), Vec2::new(120.0, 36.0));
            let restart = Rect::from_min_size(Pos2::new(shut.left() - 10.0 - 100.0, shut.top()), Vec2::new(100.0, 36.0));
            let r = widgets::button_in(ui, theme, ty, &mut self.focus, restart, "Restart", widgets::ButtonKind::Secondary);
            if widgets::activated(ctx, &r, self.focus.ring == Some(restart)) {
                self.power("reboot");
            }
            let s = widgets::button_in(ui, theme, ty, &mut self.focus, shut, "Shut down", widgets::ButtonKind::Secondary);
            if widgets::activated(ctx, &s, self.focus.ring == Some(shut)) {
                self.power("poweroff");
            }
            painter.text(Pos2::new(screen.left() + 24.0, screen.bottom() - 42.0), Align2::LEFT_CENTER, "AetherOS", ty.semibold(ty.meta), theme.colors.text_tertiary());
        });
        ctx.request_repaint_after(std::time::Duration::from_secs(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A scripted greetd: replies in order, records every request.
    struct Fake {
        replies: VecDeque<Value>,
        sent: Vec<Value>,
        out: Vec<u8>,
        pending: Vec<u8>,
    }

    impl Fake {
        fn new(replies: Vec<Value>) -> Self {
            Self { replies: replies.into(), sent: Vec::new(), out: Vec::new(), pending: Vec::new() }
        }
    }

    impl Write for Fake {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.pending.extend_from_slice(buf);
            if self.pending.len() >= 4 {
                let len = u32::from_ne_bytes(self.pending[..4].try_into().unwrap()) as usize;
                if self.pending.len() >= 4 + len {
                    let value: Value = serde_json::from_slice(&self.pending[4..4 + len]).unwrap();
                    self.pending.drain(..4 + len);
                    self.sent.push(value);
                    let reply = self.replies.pop_front().unwrap_or(json!({"type": "success"}));
                    self.out.extend(encode(&reply));
                }
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Read for Fake {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = buf.len().min(self.out.len());
            buf[..n].copy_from_slice(&self.out[..n]);
            self.out.drain(..n);
            Ok(n)
        }
    }

    #[test]
    fn a_right_password_starts_the_session() {
        let mut fake = Fake::new(vec![
            json!({"type": "auth_message", "auth_message_type": "secret", "auth_message": "Password: "}),
            json!({"type": "success"}),
            json!({"type": "success"}),
        ]);
        assert_eq!(sign_in(&mut fake, "thaer", "pw", &["/usr/bin/aether-session"]), Ok(()));
        assert_eq!(fake.sent[0], json!({"type": "create_session", "username": "thaer"}));
        assert_eq!(fake.sent[1], json!({"type": "post_auth_message_response", "response": "pw"}));
        assert_eq!(fake.sent[2]["type"], "start_session");
        assert_eq!(fake.sent[2]["cmd"], json!(["/usr/bin/aether-session"]));
    }

    #[test]
    fn a_wrong_password_cancels_and_says_so() {
        let mut fake = Fake::new(vec![
            json!({"type": "auth_message", "auth_message_type": "secret", "auth_message": "Password: "}),
            json!({"type": "error", "error_type": "auth_error", "description": "pam"}),
            json!({"type": "success"}),
        ]);
        let result = sign_in(&mut fake, "thaer", "nope", &["/usr/bin/aether-session"]);
        assert_eq!(result, Err("The password did not match this account.".into()));
        assert_eq!(fake.sent.last().unwrap()["type"], "cancel_session");
        assert!(!fake.sent.iter().any(|m| m["type"] == "start_session"));
    }

    #[test]
    fn info_messages_are_acknowledged() {
        let mut fake = Fake::new(vec![
            json!({"type": "auth_message", "auth_message_type": "info", "auth_message": "Welcome"}),
            json!({"type": "auth_message", "auth_message_type": "secret", "auth_message": "Password: "}),
            json!({"type": "success"}),
            json!({"type": "success"}),
        ]);
        assert_eq!(sign_in(&mut fake, "a", "b", &["x"]), Ok(()));
        assert_eq!(fake.sent[1], json!({"type": "post_auth_message_response", "response": null}));
    }

    #[test]
    fn people_who_can_sign_in_are_read_from_passwd() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\ngreeter:x:999:999::/var/lib/greetd:/usr/sbin/nologin\nthaer:x:1000:1000:Thaer,,,:/home/thaer:/bin/bash\nnobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin\nsvc:x:1001:1001::/srv:/bin/false\n";
        assert_eq!(accounts_from_passwd(passwd), vec![("thaer".to_string(), "Thaer".to_string())]);
    }
}
