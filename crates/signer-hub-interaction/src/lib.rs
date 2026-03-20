use std::io::{self, Write};

use anyhow::{Result, anyhow};

pub trait Interaction {
    fn prompt_text(&mut self, label: &str) -> Result<String>;

    fn prompt_secret(&mut self, label: &str) -> Result<String>;

    fn prompt_optional_text(&mut self, label: &str) -> Result<Option<String>> {
        let value = self.prompt_text(label)?;
        if value.is_empty() {
            Ok(None)
        } else {
            Ok(Some(value))
        }
    }

    fn confirm(&mut self, label: &str) -> Result<bool> {
        let answer = self.prompt_optional_text(label)?;
        Ok(!matches!(answer.as_deref(), Some("n") | Some("N")))
    }

    fn choose_password_with<G>(&mut self, generator: G) -> Result<String>
    where
        G: FnOnce() -> String,
    {
        if self.confirm("Generate random password? [Y/n]: ")? {
            let password = generator();
            println!("generated_password: {password}");
            Ok(password)
        } else {
            let password = self.prompt_secret("Enter password: ")?;
            let confirm_password = self.prompt_secret("Re-enter password: ")?;
            if password != confirm_password {
                return Err(anyhow!("The two passwords do not match"));
            }
            Ok(password)
        }
    }
}

#[derive(Debug, Default)]
pub struct TerminalInteraction;

impl Interaction for TerminalInteraction {
    fn prompt_text(&mut self, label: &str) -> Result<String> {
        print!("{label}");
        io::stdout().flush()?;
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        Ok(input.trim().to_owned())
    }

    fn prompt_secret(&mut self, label: &str) -> Result<String> {
        rpassword::prompt_password(label).map_err(|err| anyhow!(err))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use anyhow::{Result, anyhow};

    use super::Interaction;

    struct FakeInteraction {
        texts: VecDeque<String>,
        secrets: VecDeque<String>,
    }

    impl FakeInteraction {
        fn new(texts: &[&str], secrets: &[&str]) -> Self {
            Self {
                texts: texts.iter().map(|value| (*value).to_string()).collect(),
                secrets: secrets.iter().map(|value| (*value).to_string()).collect(),
            }
        }
    }

    impl Interaction for FakeInteraction {
        fn prompt_text(&mut self, _label: &str) -> Result<String> {
            self.texts
                .pop_front()
                .ok_or_else(|| anyhow!("missing fake text input"))
        }

        fn prompt_secret(&mut self, _label: &str) -> Result<String> {
            self.secrets
                .pop_front()
                .ok_or_else(|| anyhow!("missing fake secret input"))
        }
    }

    #[test]
    fn optional_prompt_returns_none_for_empty_text() {
        let mut interaction = FakeInteraction::new(&[""], &[]);
        assert_eq!(interaction.prompt_optional_text("label").unwrap(), None);
    }

    #[test]
    fn confirm_defaults_to_true() {
        let mut interaction = FakeInteraction::new(&[""], &[]);
        assert!(interaction.confirm("label").unwrap());
    }

    #[test]
    fn confirm_returns_false_for_n() {
        let mut interaction = FakeInteraction::new(&["n"], &[]);
        assert!(!interaction.confirm("label").unwrap());
    }

    #[test]
    fn confirm_returns_false_for_uppercase_n() {
        let mut interaction = FakeInteraction::new(&["N"], &[]);
        assert!(!interaction.confirm("label").unwrap());
    }

    #[test]
    fn choose_password_uses_generated_value() {
        let mut interaction = FakeInteraction::new(&[""], &[]);
        let password = interaction
            .choose_password_with(|| "random-pass".to_string())
            .unwrap();
        assert_eq!(password, "random-pass");
    }

    #[test]
    fn choose_password_accepts_matching_manual_passwords() {
        let mut interaction = FakeInteraction::new(&["n"], &["secret", "secret"]);
        let password = interaction
            .choose_password_with(|| "unused".to_string())
            .unwrap();
        assert_eq!(password, "secret");
    }

    #[test]
    fn choose_password_rejects_mismatched_passwords() {
        let mut interaction = FakeInteraction::new(&["n"], &["secret", "different"]);
        let err = interaction
            .choose_password_with(|| "unused".to_string())
            .unwrap_err();
        assert!(err.to_string().contains("do not match"));
    }
}
