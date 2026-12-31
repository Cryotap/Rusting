//! Translates chat into English on the player's own computer. The work is done
//! by translateLocally, which the player installs; Rusting only runs it. Chat
//! is a stranger's text, so it goes in on standard input and never becomes an
//! argument.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

/// Lines waiting to be shown in the player's own chat.
static OUT: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Models that are on this computer, as (language, model name).
static HAVE: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static QUEUE: Mutex<Option<SyncSender<Job>>> = Mutex::new(None);
static STARTED: Once = Once::new();

enum Job {
    Line { model: String, lang: &'static str, from: String, text: String },
    Refresh,
    Quiet,
    Available,
    Get(String),
    Remove(String),
}

/// Everyday words that mark a language out from English and from each other.
const WORDS: &[(&str, &str)] = &[
    ("es", "que hola gracias donde como pero muy tienes puedes quiero alguien vamos esta porque tambien bueno ayuda eres estoy"),
    ("fr", "bonjour salut merci avec pour mais est pas tu vous nous oui quoi bien suis quelqu aide faire comment pourquoi"),
    ("de", "ich nicht und ist das du wir aber auch hallo danke bitte kann hast bin jemand mir dich warum gut"),
    ("pt", "voce obrigado nao sim tudo bem onde vamos alguem quero tem isso muito ola aqui fazer porque ajuda"),
    ("it", "ciao grazie sono che non come dove voglio qualcuno andiamo questo anche molto bene aiuto perche sei"),
    ("nl", "ik niet het een jij wij maar ook hoe waar dank alsjeblieft kan heb ben iemand goed waarom"),
    ("pl", "nie jest czy jak gdzie dzieki prosze ktos mam chce siema tak dobrze pomocy dlaczego jestem"),
    ("cs", "ahoj dekuji prosim jsem neco kde jak nekdo mam chci dobre pomoc proc jsi"),
    ("et", "tere aitah palun kus kuidas keegi mina sina olen hea miks"),
    ("nb", "hei takk ikke jeg du vi men hvor hvordan noen kan har bra hvorfor"),
    ("is", "hallo takk ekki eg thu vid hvar hvernig einhver kann hef gott"),
];

fn plain(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ą' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'ě' | 'ę' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'ů' => 'u',
        'ç' | 'ć' | 'č' => 'c',
        'ñ' | 'ń' | 'ň' => 'n',
        'ś' | 'š' => 's',
        'ż' | 'ź' | 'ž' => 'z',
        'ř' => 'r',
        'ł' => 'l',
        other => other,
    }
}

/// The language a line looks to be in, out of those offered. Two of its
/// everyday words are needed, so ordinary English is left alone.
fn guess(text: &str, offered: &[(String, String)]) -> Option<&'static str> {
    let flat: String = text.to_lowercase().chars().map(plain).collect();
    let words: Vec<&str> = flat.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).collect();
    WORDS
        .iter()
        .filter(|(lang, _)| offered.iter().any(|(have, _)| have == lang))
        .map(|&(lang, known)| (words.iter().filter(|w| known.split(' ').any(|k| k == **w)).count(), lang))
        .max_by_key(|&(hits, _)| hits)
        .filter(|&(hits, _)| hits >= 2)
        .map(|(_, lang)| lang)
}

/// Splits "<name> words" and the usual server styles into who and what.
fn parts(line: &str) -> (&str, &str) {
    for mark in ["> ", " » ", ": "] {
        if let Some(at) = line.find(mark) {
            if at < 48 {
                return line.split_at(at + mark.len());
            }
        }
    }
    ("", line)
}

/// Takes one incoming chat line, and translates it later if it needs it.
pub fn offer(line: &str, me: &str) {
    let (from, text) = parts(line);
    if !me.is_empty() && from.contains(me) || text.len() > 400 || text.contains('§') {
        return;
    }
    let found = {
        let have = lock(&HAVE);
        guess(text, &have).and_then(|lang| have.iter().find(|(l, _)| l == lang).map(|(_, m)| (lang, m.clone())))
    };
    if let Some((lang, model)) = found {
        send(Job::Line { model, lang, from: from.to_string(), text: text.to_string() });
    }
}

/// Answers `.translate`, `.translate list`, `.translate get es` and
/// `.translate remove es`. Slow answers arrive through [`take`].
pub fn command(args: &str) -> String {
    if find().is_none() {
        return "Install translateLocally first (translatelocally.com), then type .translate again".to_string();
    }
    let mut words = args.split_whitespace();
    let (verb, lang) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let code = lang.len() == 2 && lang.bytes().all(|b| b.is_ascii_lowercase());
    match verb {
        "" => {
            send(Job::Refresh);
            "Checking your language packs...".to_string()
        }
        "list" => {
            send(Job::Available);
            "Asking which packs can be downloaded...".to_string()
        }
        "get" if code => {
            send(Job::Get(lang.to_string()));
            format!("Downloading the {lang} pack, this can take a minute...")
        }
        "remove" if code => {
            send(Job::Remove(lang.to_string()));
            format!("Removing the {lang} pack...")
        }
        _ => "Type .translate, .translate list, .translate get es, or .translate remove es".to_string(),
    }
}

/// Reads what is installed, once, so chat can be matched without being asked.
pub fn wake() {
    STARTED.call_once(|| send(Job::Quiet));
}

/// Everything ready to be shown.
pub fn take() -> Vec<String> {
    std::mem::take(&mut *lock(&OUT))
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn say(line: String) {
    let mut out = lock(&OUT);
    if out.len() < 12 {
        out.push(line);
    }
}

/// One worker does everything in turn; when chat is faster than it, lines are
/// dropped rather than piling up.
fn send(job: Job) {
    let mut queue = lock(&QUEUE);
    let sender = queue.get_or_insert_with(|| {
        let (tx, rx) = sync_channel::<Job>(8);
        std::thread::spawn(move || {
            for job in rx {
                work(job);
            }
        });
        tx
    });
    if let Err(TrySendError::Disconnected(_)) = sender.try_send(job) {
        *queue = None;
    }
}

fn work(job: Job) {
    let Some(program) = find() else { return };
    match job {
        Job::Line { model, lang, from, text } => {
            if let Some(english) = run(&program, &["-m", &model], &text, 20) {
                let english: String = english.trim().chars().filter(|c| !c.is_control() && *c != '§').take(300).collect();
                if !english.is_empty() && !english.eq_ignore_ascii_case(&text) {
                    say(format!("[{lang}] {from}{english}"));
                }
            }
        }
        Job::Quiet => {
            installed(&program);
        }
        Job::Refresh => {
            let have = installed(&program);
            if have.is_empty() {
                say("No language packs yet. Try .translate list".to_string());
            } else {
                let names: Vec<&str> = have.iter().map(|(l, _)| l.as_str()).collect();
                say(format!("Translating into English from: {}", names.join(", ")));
            }
        }
        Job::Available => {
            let found = run(&program, &["-a"], "", 60).map(|t| models(&t)).unwrap_or_default();
            let names: Vec<&str> = found.iter().map(|(l, _)| l.as_str()).collect();
            say(if names.is_empty() {
                "Nothing new to download, or no connection".to_string()
            } else {
                format!("Packs you can get with .translate get: {}", names.join(", "))
            });
        }
        Job::Get(lang) => {
            let found = run(&program, &["-a"], "", 60).map(|t| models(&t)).unwrap_or_default();
            let done = found
                .iter()
                .find(|(l, _)| *l == lang)
                .is_some_and(|(_, model)| run(&program, &["-d", model], "", 600).is_some());
            installed(&program);
            say(if done { format!("The {lang} pack is ready") } else { format!("Could not get a {lang} pack") });
        }
        Job::Remove(lang) => {
            for (l, model) in installed(&program) {
                if l == lang {
                    run(&program, &["-r", &model], "", 60);
                }
            }
            installed(&program);
            say(format!("Removed the {lang} pack"));
        }
    }
}

fn installed(program: &Path) -> Vec<(String, String)> {
    let found = run(program, &["-l"], "", 30).map(|t| models(&t)).unwrap_or_default();
    *lock(&HAVE) = found.clone();
    found
}

/// Picks the into-English models out of a listing, one for each language and
/// the small one where there is a choice. Lines end "... -m es-en-tiny".
fn models(listing: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for name in listing.lines().filter_map(|l| l.split_whitespace().last()) {
        let mut bits = name.split('-');
        let (Some(from), Some("en")) = (bits.next(), bits.next()) else { continue };
        let safe = name.len() <= 24 && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
        if !safe || from.len() != 2 {
            continue;
        }
        match found.iter_mut().find(|(l, _)| l == from) {
            Some(old) if name.ends_with("-tiny") => old.1 = name.to_string(),
            Some(_) => {}
            None => found.push((from.to_string(), name.to_string())),
        }
    }
    found
}

/// Runs the translator, giving up after `seconds`.
fn run(program: &Path, args: &[&str], input: &str, seconds: u64) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let _ = stdin.write_all(input.as_bytes()).and_then(|()| stdin.write_all(b"\n"));
    drop(stdin);
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = (&mut stdout).take(64 * 1024).read_to_string(&mut text);
        // drain the rest so a chatty program can still finish
        let _ = std::io::copy(&mut stdout, &mut std::io::sink());
        text
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return reader.join().ok().filter(|_| status.success()),
            Ok(None) if started.elapsed() < Duration::from_secs(seconds) => std::thread::sleep(Duration::from_millis(40)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// Where translateLocally usually ends up. Only full paths are used, so a
/// program dropped into the game folder is never picked up by accident.
fn find() -> Option<PathBuf> {
    let name = if cfg!(windows) { "translateLocally.exe" } else { "translateLocally" };
    let mut places: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    for var in ["ProgramFiles", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(var) {
            places.push(Path::new(&base).join("translateLocally"));
        }
    }
    places.push(PathBuf::from("/Applications/translateLocally.app/Contents/MacOS"));
    places.into_iter().filter(|p| p.is_absolute()).map(|p| p.join(name)).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_the_language_and_leaves_english() {
        let have = [("es".to_string(), "es-en-tiny".to_string()), ("de".to_string(), "de-en-tiny".to_string())];
        assert_eq!(guess("hola, ¿dónde estás? gracias", &have), Some("es"));
        assert_eq!(guess("ich bin nicht da", &have), Some("de"));
        assert_eq!(guess("anyone want to trade some iron?", &have), None);
        assert_eq!(guess("bonjour merci", &have), None);
        assert_eq!(parts("<Steve> hola: amigo"), ("<Steve> ", "hola: amigo"));
    }

    #[test]
    fn reads_the_model_list() {
        let text = "Czech-English type: base version: 1; To invoke do -m cs-en-base\n\
                    Czech-English type: tiny version: 1; To invoke do -m cs-en-tiny\n\
                    English-Czech type: tiny version: 1; To invoke do -m en-cs-tiny\n";
        assert_eq!(models(text), vec![("cs".to_string(), "cs-en-tiny".to_string())]);
    }
}
