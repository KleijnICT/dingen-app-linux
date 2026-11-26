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
    ("Actions", "Acties"),
    ("Add checklist", "Checklist toevoegen"),
    ("Add deadline", "Deadline toevoegen"),
    ("Add duration", "Duur toevoegen"),
    ("Add notes", "Notities toevoegen"),
    ("Add reminder", "Herinnering toevoegen"),
    ("Add repeat", "Herhaling toevoegen"),
    ("Add tags", "Tags toevoegen"),
    ("Add tag…", "Tag toevoegen…"),
    ("After completion", "Na afronden"),
    ("Area actions", "Gebiedsacties"),
    ("Area title", "Gebiedstitel"),
    ("Cancel", "Annuleren"),
    ("Checklist item", "Checklistitem"),
    ("Complete project", "Project afronden"),
    ("Convert to project", "Omzetten naar project"),
    ("Deadline, days after", "Deadline, dagen erna"),
    ("Delete", "Verwijderen"),
    ("Delete area", "Gebied verwijderen"),
    ("Delete heading", "Kop verwijderen"),
    ("Delete project", "Project verwijderen"),
    ("Delete these {n} tasks?", "Deze {n} taken verwijderen?"),
    ("Delete this area with all its projects and tasks?", "Dit gebied met alle projecten en taken erin verwijderen?"),
    ("Delete this project and its tasks?", "Dit project met zijn taken verwijderen?"),
    ("Delete this task?", "Deze taak verwijderen?"),
    ("Delete {n}", "{n} verwijderen"),
    ("Delete “{name}”? It comes off its tasks; the tasks stay.", "“{name}” verwijderen? De tag gaat van zijn taken af; de taken blijven."),
    ("Delete “{name}”? It comes off its tasks; the tasks stay. The tags directly under it move to the top level.", "“{name}” verwijderen? De tag gaat van zijn taken af; de taken blijven. De tags direct eronder gaan naar het bovenste niveau."),
    ("Desired outcome, e.g. Bathroom is tiled", "Gewenste uitkomst, bijv. Badkamer is betegeld"),
    ("Duplicate", "Dupliceren"),
    ("Every", "Elke"),
    ("From", "Vanaf"),
    ("Heading actions", "Kopacties"),
    ("Icon and colour", "Icoon en kleur"),
    ("List", "Lijst"),
    ("Mark as done", "Markeer als klaar"),
    ("Mark as open", "Markeer als open"),
    ("Mark item as done", "Item afvinken"),
    ("Mark item as open", "Item heropenen"),
    ("Move", "Verplaatsen"),
    ("Move to a list", "Naar een lijst verplaatsen"),
    ("Move under…", "Verplaats onder…"),
    ("New area", "Nieuw gebied"),
    ("New heading", "Nieuwe kop"),
    ("New item", "Nieuw item"),
    ("New name for {name}", "Nieuwe naam voor {name}"),
    ("New project", "Nieuw project"),
    ("New tag…", "Nieuwe tag…"),
    ("New task", "Nieuwe taak"),
    ("Next week", "Volgende week"),
    ("No area", "Geen gebied"),
    ("No project or area", "Geen project of gebied"),
    ("No tags yet. Type a name above and press Enter.", "Nog geen tags. Typ hierboven een naam en druk op Enter."),
    ("No tags yet. Type a name to add one.", "Nog geen tags. Typ een naam om er een toe te voegen."),
    ("None", "Geen"),
    ("OK", "OK"),
    ("On schedule", "Op schema"),
    ("Open tasks: {count}", "Open taken: {count}"),
    ("Organisation", "Organisatie"),
    ("Other duration, in minutes", "Andere duur, in minuten"),
    ("Pick a date", "Kies een datum"),
    ("Plan a task for today, or pick one from Anytime.", "Plan een taak voor vandaag, of kies er een uit Op elk moment."),
    ("Plan when", "Inplannen"),
    ("Planning", "Planning"),
    ("Project actions", "Projectacties"),
    ("Reminder time", "Tijd van de herinnering"),
    ("Remove deadline", "Deadline weghalen"),
    ("Remove duration", "Duur weghalen"),
    ("Remove item", "Item verwijderen"),
    ("Remove tag {name}", "Tag {name} verwijderen"),
    ("Reopen project", "Project heropenen"),
    ("Repeat…", "Herhaal…"),
    ("Save", "Opslaan"),
    ("Stop repeating", "Stop herhaling"),
    ("Task actions", "Taakacties"),
    ("Tasks with a later date show up here, day by day.", "Taken met een latere datum verschijnen hier, dag voor dag."),
    ("There is already a tag called “{name}”.", "Er is al een tag met de naam “{name}”."),
    ("Time", "Tijd"),
    ("Top level", "Bovenste niveau"),
    ("Until", "Tot en met"),
    ("What you capture without a place lands here first.", "Wat je vastlegt zonder plek, komt eerst hier."),
    ("What you complete is kept here.", "Wat je afrondt, wordt hier bewaard."),
    ("days", "dagen"),
    ("months", "maanden"),
    ("no end", "geen einde"),
    ("none", "niets"),
    ("other", "anders"),
    ("today", "vandaag"),
    ("weeks", "weken"),
    ("years", "jaar"),
    ("{done} of {total}", "{done} van {total}"),
    ("{n} selected", "{n} geselecteerd"),
    ("A goal with an end, made of tasks.", "Een doel met een einde, opgebouwd uit taken."),
    ("A part of life with no end, like work or home.", "Een deel van je leven zonder einde, zoals werk of thuis."),
    ("Collapse", "Inklappen"),
    ("Collapse sidebar", "Zijbalk inklappen"),
    ("Expand", "Uitklappen"),
    ("Expand sidebar", "Zijbalk uitklappen"),
    ("New List", "Nieuwe lijst"),
    ("Nothing found", "Niets gevonden"),
    ("Reminders on this device", "Herinneringen op dit apparaat"),
    ("Reminders work on this device.", "Herinneringen werken op dit apparaat."),
    ("Resize sidebar", "Breedte van de zijbalk aanpassen"),
    ("Resize task panel", "Breedte van het taakpaneel aanpassen"),
    ("Search", "Zoeken"),
    ("Search tasks, projects and areas", "Zoek taken, projecten en gebieden"),
    ("Send a test notification", "Proefmelding sturen"),
    ("Try another word, or fewer words.", "Probeer een ander woord, of minder woorden."),
    ("Untitled", "Zonder titel"),
    ("All", "Alle"),
    ("Already have an account? Sign in", "Al een account? Inloggen"),
    ("An account with this email address already exists.", "Er bestaat al een account met dit e-mailadres."),
    ("Area", "Gebied"),
    ("Back to sign in", "Terug naar inloggen"),
    ("By project", "Per project"),
    ("Check the email address and use a password of at least 8 characters.", "Controleer het e-mailadres en kies een wachtwoord van minstens 8 tekens."),
    ("Copy link", "Link kopiëren"),
    ("Create account", "Account aanmaken"),
    ("Create an account.", "Maak een account aan."),
    ("Delete these tasks?", "Deze taken verwijderen?"),
    ("Email address or password is incorrect.", "E-mailadres of wachtwoord klopt niet."),
    ("Enter one of your recovery codes. Each one works once.", "Vul een van je herstelcodes in. Elke code werkt één keer."),
    ("Enter the 6-digit code from your authenticator app.", "Vul de code van 6 cijfers uit je authenticator-app in."),
    ("Enter your email address. If it belongs to an account, you get a link to choose a new password.", "Vul je e-mailadres in. Hoort er een account bij, dan krijg je een link om een nieuw wachtwoord te kiezen."),
    ("Filter", "Filteren"),
    ("Forgot password?", "Wachtwoord vergeten?"),
    ("If {email} belongs to an account, a link is on its way. It works once, for one hour. Check your spam folder too.", "Als {email} bij een account hoort, is er een link onderweg. Die werkt één keer, een uur lang. Kijk ook in je spammap."),
    ("Invitation link", "Uitnodigingslink"),
    ("My order", "Mijn volgorde"),
    ("No account yet? Register", "Nog geen account? Registreren"),
    ("Off", "Uit"),
    ("Only today's tasks, full width (F; Esc to leave)", "Alleen de taken van vandaag, volle breedte (F; Esc om te sluiten)"),
    ("Open", "Openen"),
    ("Recovery code", "Herstelcode"),
    ("Registration is closed on this server.", "Registratie is gesloten op deze server."),
    ("Send link", "Stuur link"),
    ("Signing in took too long. Sign in again.", "Inloggen duurde te lang. Log opnieuw in."),
    ("That code is not correct. Try the newest one from the app.", "Die code klopt niet. Probeer de nieuwste uit de app."),
    ("This account is blocked. Ask the administrator of this server.", "Dit account is geblokkeerd. Vraag de beheerder van deze server."),
    ("This invitation link has already been used. Sign in, or ask for a new one.", "Deze uitnodigingslink is al gebruikt. Log in, of vraag om een nieuwe."),
    ("This invitation link has been withdrawn. Ask for a new one.", "Deze uitnodigingslink is ingetrokken. Vraag om een nieuwe."),
    ("This invitation link has expired. Ask for a new one.", "Deze uitnodigingslink is verlopen. Vraag om een nieuwe."),
    ("This invitation link is not valid. Ask for a new one.", "Deze uitnodigingslink is niet geldig. Vraag om een nieuwe."),
    ("This server cannot send mail.", "Deze server kan geen mail versturen."),
    ("This server is invite-only. Ask its administrator for an invitation link.", "Op deze server kun je alleen op uitnodiging een account maken. Vraag de beheerder om een uitnodigingslink."),
    ("Too many attempts. Try again in fifteen minutes.", "Te veel pogingen. Probeer het over een kwartier opnieuw."),
    ("Use a recovery code", "Gebruik een herstelcode"),
    ("Use the code from the app", "Gebruik de code uit de app"),
    ("View options", "Weergaveopties"),
    ("Welcome. Create the first account on this server.", "Welkom. Maak het eerste account aan op deze server."),
    ("You used a recovery code. {n} left.", "Je hebt een herstelcode gebruikt. Nog {n} over."),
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

/// The language of the app: `nl` or `en`, for what the server writes (mail).
pub fn language() -> &'static str {
    if dutch() {
        "nl"
    } else {
        "en"
    }
}
