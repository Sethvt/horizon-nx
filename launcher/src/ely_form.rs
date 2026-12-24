//! The Ely.by sign-in form: login, password and, when Ely.by asks for it, the two-factor code.
//! The password lives only in this form until the sign-in thread takes it, and is wiped when the
//! sign-in ends or is cancelled. Drawn inside `sign_in_parts` (Settings, the owner page).

use super::*;

/// One field of the form.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EField {
    Login,
    Password,
    Totp,
}

pub(crate) struct ElyForm {
    pub(crate) login: line_edit::LineEdit,
    pub(crate) password: line_edit::LineEdit,
    pub(crate) totp: line_edit::LineEdit,
    /// Ely.by said the account has two-factor authentication: show the code field.
    pub(crate) needs_totp: bool,
    /// Which field has focus (the handles are [`Launcher::ely_focus`], made once at start).
    pub(crate) focused: [bool; 3],
}

impl ElyForm {
    pub(crate) fn new(login: String) -> Self {
        Self {
            login: line_edit::LineEdit::new(login, 254, 32),
            password: line_edit::LineEdit::new(String::new(), 256, 32),
            totp: line_edit::LineEdit::new(String::new(), 8, 8),
            needs_totp: false,
            focused: [false; 3],
        }
    }

    fn edit(&mut self, f: EField) -> &mut line_edit::LineEdit {
        match f {
            EField::Login => &mut self.login,
            EField::Password => &mut self.password,
            EField::Totp => &mut self.totp,
        }
    }

    fn index(f: EField) -> usize {
        match f {
            EField::Login => 0,
            EField::Password => 1,
            EField::Totp => 2,
        }
    }

    pub(crate) fn credentials(&self) -> account::Credentials {
        account::Credentials {
            login: self.login.text().trim().to_owned(),
            password: self.password.text().to_owned(),
            totp: self
                .needs_totp
                .then(|| self.totp.text().trim().to_owned())
                .filter(|c| !c.is_empty()),
        }
    }

    pub(crate) fn ready(&self) -> bool {
        !self.login.text().trim().is_empty()
            && !self.password.text().is_empty()
            && (!self.needs_totp || !self.totp.text().trim().is_empty())
    }
}

impl Launcher {
    /// Called every frame with the window (as the other fields' focus is).
    pub(crate) fn note_ely_focus(&mut self, window: &Window) {
        let focus = &self.ely_focus;
        if let Some(form) = &mut self.ely_form {
            for i in 0..3 {
                form.focused[i] = focus[i].is_focused(window);
            }
        }
    }

    /// Open the form: for a new account, or to sign `target` in again.
    pub(crate) fn open_ely_form(&mut self, target: Option<&account::Account>) {
        let login = target.map(|a| a.name.clone()).unwrap_or_default();
        self.ely_form = Some(ElyForm::new(login));
    }

    /// Start the sign-in with what the form holds.
    pub(crate) fn submit_ely_form(&mut self) {
        let Some(form) = &self.ely_form else { return };
        if !form.ready() {
            return;
        }
        let creds = form.credentials();
        if let Some(old) = self.sign_in.take() {
            old.cancel();
        }
        self.sign_in = Some(match &self.sign_in_target {
            Some(account) => SignIn::start_for(account.clone(), creds),
            None => SignIn::start(creds),
        });
        self.sign_in_state = Some(SignInState::Starting);
    }

    /// What a finished sign-in means for the form: Ely.by wants the two-factor code (keep the
    /// form, show the code field), or it is over (drop the form and the password with it).
    pub(crate) fn ely_form_after(&mut self, state: &SignInState) {
        match state {
            SignInState::Done(Err(e)) if e.as_str() == account::NEEDS_TOTP => {
                if let Some(form) = &mut self.ely_form {
                    form.needs_totp = true;
                    form.totp = line_edit::LineEdit::new(String::new(), 8, 8);
                }
            }
            SignInState::Done(Err(_)) => {
                // Keep the login, wipe the password so it is typed again.
                if let Some(form) = &mut self.ely_form {
                    form.password = line_edit::LineEdit::new(String::new(), 256, 32);
                }
            }
            SignInState::Done(Ok(_)) => self.ely_form = None,
            _ => {}
        }
    }

    fn ely_field(
        &self,
        f: EField,
        label: &'static str,
        placeholder: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let t = self.theme;
        let form = self.ely_form.as_ref()?;
        let i = ElyForm::index(f);
        let focused = form.focused[i];
        let (edit, mask) = match f {
            EField::Login => (&form.login, false),
            EField::Password => (&form.password, true),
            EField::Totp => (&form.totp, false),
        };
        let id: &'static str = match f {
            EField::Login => "ely-login",
            EField::Password => "ely-password",
            EField::Totp => "ely-totp",
        };
        let field = div()
            .id(id)
            .track_focus(&self.ely_focus[i])
            .flex()
            .items_center()
            .w(px(300.))
            .h(px(30.))
            .px(px(12.))
            .overflow_hidden()
            .border_2()
            .border_color(if focused { t.accent } else { t.outline })
            .bg(t.well)
            .text_size(px(13.))
            .cursor_text()
            .child(line_edit::content(edit, &t, focused, false, mask, placeholder))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                window.focus(&this.ely_focus[i], cx);
                cx.notify();
            }))
            .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                let Some(form) = &mut this.ely_form else { return };
                match line_edit::handle(form.edit(f), ev, cx) {
                    line_edit::Key::Pass => return,
                    line_edit::Key::Escape => window.blur(cx),
                    line_edit::Key::Enter => {
                        let next = match f {
                            EField::Login => Some(1),
                            EField::Password if form.needs_totp => Some(2),
                            _ => None,
                        };
                        match next {
                            Some(n) => {
                                let handle = this.ely_focus[n].clone();
                                window.focus(&handle, cx);
                            }
                            None => this.submit_ely_form(),
                        }
                    }
                    _ => {}
                }
                cx.stop_propagation();
                cx.notify();
            }));
        let field = line_edit::mouse(field, cx, move |this: &mut Launcher| {
            this.ely_form
                .as_mut()
                .expect("the form is drawn only while it exists")
                .edit(f)
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_size(px(12.)).child(tr(label)))
                .child(field)
                .into_any_element(),
        )
    }

    /// The form's fields, for the sign-in row's detail.
    pub(crate) fn ely_form_fields(&self, cx: &mut Context<Self>) -> Option<Div> {
        let form = self.ely_form.as_ref()?;
        let needs_totp = form.needs_totp;
        let mut col = div().flex().flex_col().gap(px(6.));
        col = col.children(self.ely_field(
            EField::Login,
            "Ely.by nickname or e-mail",
            "Nickname or e-mail",
            cx,
        ));
        col = col.children(self.ely_field(EField::Password, "Password", "Password", cx));
        if needs_totp {
            col = col.children(self.ely_field(
                EField::Totp,
                "Two-factor code",
                "123456",
                cx,
            ));
        }
        Some(col)
    }
}
