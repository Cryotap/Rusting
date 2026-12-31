//! Translates chat into English on the player's own computer. The engine and
//! language packs are fetched by the Java side, which checks every file, into
//! one folder per language. Chat is a stranger's text, so it goes to the engine
//! on standard input and never becomes an argument.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Lines waiting to be shown in the player's own chat.
static OUT: Mutex<Vec<String>> = Mutex::new(Vec::new());
static QUEUE: Mutex<Option<SyncSender<Job>>> = Mutex::new(None);
/// Languages with a pack to download. The Java side holds their checksums.
const LANGS: &str = "es fr de it pt nl pl ru uk tr cs sv da nb fi ro hu el ja ko zh ar hi id vi";

struct Job {
    pack: PathBuf,
    lang: &'static str,
    from: String,
    text: String,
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
    ("ro", "salut multumesc nu este sunt unde cum vreau cineva bine ajutor pentru ce esti"),
    ("hu", "szia koszonom nem igen hogy hol van valaki akarok jo segitseg miert vagyok"),
    ("fi", "moi hei kiitos en ole mita missa joku haluan hyva apua miksi olen"),
    ("sv", "hej tack inte jag du vi men var hur nagon kan har bra varfor"),
    ("da", "hej tak ikke jeg du vi men hvor hvordan nogen kan har godt hvorfor"),
    ("tr", "merhaba selam tesekkurler evet hayir degil nerede nasil biri istiyorum iyi yardim neden bir"),
    ("id", "halo terima kasih tidak saya kamu kita dimana bagaimana ada mau bagus tolong kenapa"),
    ("vi", "xin chao cam khong toi ban chung dau sao muon tot giup gi"),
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

/// Languages told apart by their alphabet alone.
fn script(text: &str) -> Option<&'static str> {
    let count = |from: char, to: char| text.chars().filter(|&c| c >= from && c <= to).count();
    if count('\u{3040}', '\u{30ff}') >= 2 {
        Some("ja")
    } else if count('\u{ac00}', '\u{d7af}') >= 2 {
        Some("ko")
    } else if count('\u{4e00}', '\u{9fff}') >= 2 {
        Some("zh")
    } else if count('\u{400}', '\u{4ff}') >= 3 {
        Some(if text.chars().any(|c| "іїєґІЇЄҐ".contains(c)) { "uk" } else { "ru" })
    } else if count('\u{370}', '\u{3ff}') >= 3 {
        Some("el")
    } else if count('\u{600}', '\u{6ff}') >= 3 {
        Some("ar")
    } else if count('\u{900}', '\u{97f}') >= 3 {
        Some("hi")
    } else {
        None
    }
}

/// The language a line looks to be in, out of those installed. Latin ones need
/// two of their everyday words, so ordinary English is left alone.
fn guess(text: &str, installed: impl Fn(&str) -> bool) -> Option<&'static str> {
    if let Some(lang) = script(text) {
        return Some(lang).filter(|l| installed(l));
    }
    let flat: String = text.to_lowercase().chars().map(plain).collect();
    let words: Vec<&str> = flat.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).collect();
    WORDS
        .iter()
        .map(|&(lang, known)| (words.iter().filter(|w| known.split(' ').any(|k| k == **w)).count(), lang))
        .filter(|&(hits, lang)| hits >= 2 && installed(lang))
        .max_by_key(|&(hits, _)| hits)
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

fn ready(dir: &Path, lang: &str) -> bool {
    dir.join(lang).join("config.yml").is_file()
}

fn engine(pack: &Path) -> PathBuf {
    pack.with_file_name(if cfg!(windows) { "engine.exe" } else { "engine" })
}

/// Takes one incoming chat line, and translates it later if it needs it.
pub fn offer(line: &str, me: &str, dir: &Path) {
    let (from, text) = parts(line);
    if !me.is_empty() && from.contains(me) || text.len() > 400 || text.contains('§') {
        return;
    }
    if let Some(lang) = guess(text, |l| ready(dir, l)) {
        send(Job { pack: dir.join(lang), lang, from: from.to_string(), text: text.to_string() });
    }
}

/// Answers `.translate`, `.translate list`, `.translate get es` and
/// `.translate remove es`. A download is passed to the Java side as a line
/// starting with U+0001, which no translation can contain.
pub fn command(args: &str, dir: &Path) -> String {
    let mut words = args.split_whitespace();
    let (verb, lang) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let known = LANGS.split(' ').any(|l| l == lang);
    match verb {
        "" => {
            let have: Vec<&str> = LANGS.split(' ').filter(|l| ready(dir, l)).collect();
            if have.is_empty() {
                "No language packs yet. Try .translate list".to_string()
            } else {
                format!("Translating into English from: {}", have.join(", "))
            }
        }
        "list" => format!("Get one with .translate get: {LANGS}"),
        "get" if known => {
            say(format!("\u{1}{lang}\u{1}{}", dir.display()));
            format!("Downloading the {lang} pack...")
        }
        "remove" if known => match std::fs::remove_dir_all(dir.join(lang)) {
            Ok(()) => format!("Removed the {lang} pack"),
            Err(_) => format!("There is no {lang} pack to remove"),
        },
        _ => "Type .translate, .translate list, .translate get es, or .translate remove es".to_string(),
    }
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

fn work(Job { pack, lang, from, text }: Job) {
    if let Some(english) = run(&pack, &text, 30) {
        let english: String = english.trim().chars().filter(|c| !c.is_control() && *c != '§').take(300).collect();
        if !english.is_empty() && !english.eq_ignore_ascii_case(&text) {
            say(format!("[{lang}] {from}{english}"));
        }
    }
}

/// Runs the engine on one pack, giving up after `seconds`.
fn run(pack: &Path, input: &str, seconds: u64) -> Option<String> {
    let mut command = Command::new(engine(pack));
    command
        .args(["--model-config-paths", "config.yml"])
        .current_dir(pack)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // without this Windows opens a console window over the game
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    let mut child = command.spawn().ok()?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_the_language_and_leaves_english() {
        let have = |l: &str| ["es", "de", "ru"].contains(&l);
        assert_eq!(guess("hola, ¿dónde estás? gracias", have), Some("es"));
        assert_eq!(guess("ich bin nicht da", have), Some("de"));
        assert_eq!(guess("привет всем", have), Some("ru"));
        assert_eq!(guess("こんにちは", have), None);
        assert_eq!(guess("anyone want to trade some iron?", have), None);
        assert_eq!(guess("bonjour merci", have), None);
        assert_eq!(parts("<Steve> hola: amigo"), ("<Steve> ", "hola: amigo"));
    }

    #[test]
    fn only_known_packs_are_touched() {
        let dir = std::env::temp_dir().join("rusting-no-packs");
        assert!(command("remove ..", &dir).starts_with("Type"));
        assert!(command("get xx", &dir).starts_with("Type"));
        assert!(command("", &dir).starts_with("No language"));
    }
}
