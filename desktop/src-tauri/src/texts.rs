//! The words of the tray and the update hint, in the languages of the web UI.
//! The setup page has its own (src/main.js).

pub struct Texts {
    pub open: &'static str,
    pub change_gateway: &'static str,
    pub autostart: &'static str,
    pub quit: &'static str,
    pub update_title: &'static str,
    /// `{latest}` and `{current}` are replaced by the versions.
    pub update_message: &'static str,
    pub download: &'static str,
    pub later: &'static str,
}

const ENGLISH: Texts = Texts {
    open: "Open",
    change_gateway: "Change gateway…",
    autostart: "Start with the system",
    quit: "Quit",
    update_title: "Update available",
    update_message: "Version {latest} is available (you have {current}). Open the download page?",
    download: "Download",
    later: "Later",
};

const GERMAN: Texts = Texts {
    open: "Öffnen",
    change_gateway: "Gateway wechseln…",
    autostart: "Mit dem System starten",
    quit: "Beenden",
    update_title: "Update verfügbar",
    update_message: "Version {latest} ist verfügbar (installiert ist {current}). Download-Seite öffnen?",
    download: "Herunterladen",
    later: "Später",
};

const FRENCH: Texts = Texts {
    open: "Ouvrir",
    change_gateway: "Changer de passerelle…",
    autostart: "Lancer au démarrage du système",
    quit: "Quitter",
    update_title: "Mise à jour disponible",
    update_message: "La version {latest} est disponible (version installée : {current}). Ouvrir la page de téléchargement ?",
    download: "Télécharger",
    later: "Plus tard",
};

/// The texts for a locale like `de-DE`; English when there are none.
fn texts_for(locale: &str) -> &'static Texts {
    match locale.split(['-', '_']).next() {
        Some("de") => &GERMAN,
        Some("fr") => &FRENCH,
        _ => &ENGLISH,
    }
}

pub fn texts() -> &'static Texts {
    texts_for(&sys_locale::get_locale().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_language_of_the_system() {
        assert_eq!(texts_for("de-AT").quit, "Beenden");
        assert_eq!(texts_for("fr_FR").quit, "Quitter");
        assert_eq!(texts_for("nl-NL").quit, "Quit");
        assert_eq!(texts_for("").quit, "Quit");
    }
}
