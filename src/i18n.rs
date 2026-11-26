//! The words of the app, in English and Dutch like the web app.

use std::sync::OnceLock;

const NL: &[(&str, &str)] = &[
    ("Inbox", "Inbox"),
    ("Today", "Vandaag"),
    ("Upcoming", "Binnenkort"),
    ("Anytime", "Op elk moment"),
    ("Someday", "Ooit"),
    ("Logbook", "Logboek"),
    ("Morning", "Ochtend"),
    ("Afternoon", "Middag"),
    ("Evening", "Avond"),
    ("Tomorrow", "Morgen"),
    ("Yesterday", "Gisteren"),
    ("Completed", "Afgerond"),
    ("Projects", "Projecten"),
    ("Server", "Server"),
    ("Email", "E-mail"),
    ("Password", "Wachtwoord"),
    ("Sign in", "Inloggen"),
    ("Sign out", "Uitloggen"),
    ("Code", "Code"),
    ("Verify", "Controleren"),
    ("Back", "Terug"),
    ("Sign in to continue.", "Log in om verder te gaan."),
    ("Email address", "E-mailadres"),
    ("Self-hosted", "Zelf gehost"),
    ("Server address", "Serveradres"),
    (
        "Enter the code from your authenticator app, or a recovery code",
        "Vul de code uit je authenticator-app in, of een herstelcode",
    ),
    ("Synced", "Gesynchroniseerd"),
    ("Syncing…", "Synchroniseren…"),
    ("Offline", "Offline"),
    ("Update needed", "Update nodig"),
    ("Sync now", "Nu synchroniseren"),
    ("Settings", "Instellingen"),
    ("Close", "Sluiten"),
    ("Your Inbox is empty", "Je Inbox is leeg"),
    (
        "What you capture without a place lands here first.",
        "Wat je vastlegt zonder plek, komt eerst hier.",
    ),
    ("Nothing planned for today", "Niets gepland voor vandaag"),
    (
        "Plan a task for today, or pick one from Anytime.",
        "Plan een taak voor vandaag, of kies er een uit Op elk moment.",
    ),
    ("Nothing planned", "Niets gepland"),
    (
        "Tasks with a later date show up here, day by day.",
        "Taken met een latere datum verschijnen hier, dag voor dag.",
    ),
    ("Nothing available right now", "Niets beschikbaar op dit moment"),
    (
        "Tasks you can start at any time show up here.",
        "Taken waar je op elk moment aan kunt beginnen, verschijnen hier.",
    ),
    ("Nothing for someday", "Niets voor ooit"),
    (
        "Park ideas here that you do not want to commit to yet.",
        "Zet hier ideeën neer waar je je nog niet aan wilt binden.",
    ),
    ("Nothing completed yet", "Nog niets afgerond"),
    (
        "What you complete is kept here.",
        "Wat je afrondt, wordt hier bewaard.",
    ),
    ("No tasks yet", "Nog geen taken"),
    (
        "Tasks in this project show up here.",
        "Taken in dit project verschijnen hier.",
    ),
    ("Nothing in this area yet", "Nog niets in dit gebied"),
    (
        "Projects and tasks in this area stay together here.",
        "Projecten en taken in dit gebied blijven hier bij elkaar.",
    ),
    ("When", "Wanneer"),
    ("Deadline", "Deadline"),
    ("Daypart", "Dagdeel"),
    ("Duration", "Duur"),
    ("Reminder", "Herinnering"),
    ("Repeat", "Herhalen"),
    ("Tags", "Tags"),
    ("Checklist", "Checklist"),
    ("Notes", "Notities"),
    ("Canceled", "Geannuleerd"),
    (
        "This address is not a Dingen server.",
        "Dit adres is geen Dingen-server.",
    ),
    (
        "The server could not be reached.",
        "De server is niet bereikbaar.",
    ),
    (
        "Wrong email address or password.",
        "Onjuist e-mailadres of wachtwoord.",
    ),
    ("This account is blocked.", "Dit account is geblokkeerd."),
    (
        "Too many attempts. Try again in a while.",
        "Te veel pogingen. Probeer het later opnieuw.",
    ),
    ("Wrong code.", "Onjuiste code."),
    (
        "The code took too long. Sign in again.",
        "De code duurde te lang. Log opnieuw in.",
    ),
    ("Signing in failed.", "Inloggen is mislukt."),
    (
        "Your session has ended. Sign in again.",
        "Je sessie is verlopen. Log opnieuw in.",
    ),
    (
        "The system keyring is not available, so you will be asked to sign in again next time.",
        "De sleutelbos van het systeem is niet beschikbaar; de volgende keer moet je opnieuw inloggen.",
    ),
    ("every day", "elke dag"),
    ("every week", "elke week"),
    ("every month", "elke maand"),
    ("every year", "elk jaar"),
    ("every {n} days", "elke {n} dagen"),
    ("every {n} weeks", "elke {n} weken"),
    ("every {n} months", "elke {n} maanden"),
    ("every {n} years", "elke {n} jaar"),
    ("after completion", "na afronden"),
    ("{n} days before, {time}", "{n} dagen ervoor, {time}"),
    ("1 day before, {time}", "1 dag ervoor, {time}"),
];

fn dutch() -> bool {
    static DUTCH: OnceLock<bool> = OnceLock::new();
    *DUTCH.get_or_init(|| {
        // Omarchy keeps the chosen language in a file; elsewhere the locale says it.
        let omarchy = std::env::var("HOME")
            .ok()
            .and_then(|home| std::fs::read_to_string(format!("{home}/.config/omarchy/language")).ok());
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()));
        omarchy
            .or(locale)
            .is_some_and(|language| language.trim().to_lowercase().starts_with("nl"))
    })
}

/// The text in the user's language.
pub fn tr(english: &'static str) -> &'static str {
    if dutch() {
        NL.iter()
            .find(|(en, _)| *en == english)
            .map(|(_, nl)| *nl)
            .unwrap_or(english)
    } else {
        english
    }
}

/// The letter for hours in a duration: `1h30` or `1u30`.
pub fn hour_unit() -> &'static str {
    if dutch() {
        "u"
    } else {
        "h"
    }
}
