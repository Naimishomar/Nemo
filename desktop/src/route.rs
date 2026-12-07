//! Deterministic routing: who, where, which language, yes/no. Runs in microseconds and never
//! invents a channel the speaker didn't say, which a small LLM does.

use crate::chat::User;
use crate::trackers::Project;
use std::time::Duration;

const GENERIC: &[&str] = &["team", "group", "channel", "chat", "the", "and", "wale", "wala"];

fn norm(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_alphanumeric() { c.to_lowercase().next().unwrap() } else { ' ' }).collect();
    format!(" {} ", t.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn parts(name: &str) -> Vec<String> {
    norm(name).split_whitespace().filter(|p| p.len() >= 3 && !GENERIC.contains(p)).map(String::from).collect()
}

/// Every item that matches best (most name parts said). More than one means the speaker was
/// ambiguous ("Abhinav" with two Abhinavs) and the app asks instead of guessing.
pub fn top<'a, T>(text: &str, items: &'a [T], name: impl Fn(&T) -> &str) -> Vec<&'a T> {
    let t = norm(text);
    let scored: Vec<(usize, &T)> = items.iter().map(|it| (parts(name(it)).iter().filter(|p| t.contains(&format!(" {p} "))).count(), it)).collect();
    let max = scored.iter().map(|(s, _)| *s).max().unwrap_or(0);
    if max == 0 {
        return vec![];
    }
    scored.into_iter().filter(|(s, _)| *s == max).map(|(_, it)| it).collect()
}

fn best<'a, T>(text: &str, items: &'a [T], name: impl Fn(&T) -> &str) -> Option<&'a T> {
    top(text, items, name).into_iter().next()
}

#[cfg(test)]
pub fn channel<'a>(text: &str, channels: &'a [crate::chat::Channel]) -> Option<&'a crate::chat::Channel> {
    best(text, channels, |c| &c.name)
}

pub fn user<'a>(text: &str, users: &'a [User]) -> Option<&'a User> {
    best(text, users, |u| &u.name)
}


/// "@all", "sabko", "everyone": tag the whole group.
pub fn everyone(text: &str) -> bool {
    let t = norm(text);
    if has_phrase(&t, &["everyone", "everybody", "sabko", "sab ko", "sabhi ko", "sab log", "sab logo", "sab logon", "poori team", "puri team", "at channel", "at here"]) {
        return true;
    }
    // "@all" reaches us as "all"; skip the everyday phrases that also contain it.
    has_phrase(&t, &["all"]) && !has_phrase(&t, &["all right", "all good", "all the best", "all done", "all set", "at all"])
}

/// The answer to "kaun sa?": an option named ("Sharma", "acme"), "DM", or its place ("pehla",
/// "second", "2"). None when the answer fits no option or more than one.
pub fn pick(text: &str, labels: &[String]) -> Option<usize> {
    let t = norm(text);
    // a lone option ("DM karun?") also takes a plain yes
    if labels.len() == 1 && reply(text) == Reply::Send {
        return Some(0);
    }
    let named = top(text, labels, |l| l.as_str());
    if named.len() == 1 {
        return labels.iter().position(|l| std::ptr::eq(l, named[0]));
    }
    if direct(text) {
        if let Some(i) = labels.iter().position(|l| l == "DM") {
            return Some(i);
        }
    }
    const PLACES: [&[&str]; 6] = [
        &["1", "pehla", "pehle", "pahla", "pahle", "pehli", "first"],
        &["2", "dusra", "dusre", "doosra", "doosre", "dusri", "second"],
        &["3", "teesra", "teesre", "tisra", "tisre", "teesri", "third"],
        &["4", "chautha", "chauthe", "chauthi", "fourth"],
        &["5", "paanchva", "panchva", "paanchvi", "fifth"],
        &["6", "chhatha", "chhathe", "sixth"],
    ];
    // Bare counting words ("do", "ek") are everyday Hindi, so they count only as a short answer.
    const COUNTS: [&str; 6] = ["ek", "do", "teen", "char", "paanch", "chhe"];
    let short = t.split_whitespace().count() <= 2;
    let i = PLACES.iter().position(|ws| has_phrase(&t, ws)).or_else(|| short.then(|| COUNTS.iter().position(|w| has_phrase(&t, &[w]))).flatten())?;
    (i < labels.len()).then_some(i)
}

pub fn language(text: &str) -> Option<&'static str> {
    let t = norm(text);
    [("english", "en"), ("hinglish", "hinglish"), ("hindi", "hi"), ("urdu", "ur")]
        .into_iter()
        .find(|(kw, _)| [" me ", " mein ", " mai ", " main "].iter().any(|m| t.contains(&format!(" {kw}{m}"))) || t.contains(&format!(" in {kw} ")))
        .map(|(_, code)| code)
}

fn has_phrase(t: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| t.contains(&format!(" {p} ")))
}

/// "nahi kare to Rahul ko batana": splits off the escalation part, so the owner is found in the
/// head and the escalation contact in the tail.
pub fn split_escalation(text: &str) -> (String, Option<String>) {
    const MARKERS: &[&str] = &["escalate", "nahi kare to", "na kare to", "nahi kiya to", "jawab na de to", "reply na kare to", "nahi sune to", "if he doesn t", "if she doesn t", "if they don t", "otherwise tell"];
    let t = norm(text);
    match MARKERS.iter().filter_map(|m| t.find(&format!(" {m} "))).min() {
        Some(i) => (t[..i].to_string(), Some(t[i..].to_string())),
        None => (t, None),
    }
}

/// "2 ghante me check karna", "follow up in 30 minutes": only with a follow-up cue, so
/// "2 ghante me deploy karna" stays part of the message.
pub fn follow_up(text: &str) -> Option<Duration> {
    let t = norm(text);
    if !has_phrase(&t, &["check", "follow", "followup", "yaad", "remind", "reminder", "puchna", "poochna", "puchhna", "dekh lena", "pata karna"]) {
        return None;
    }
    if has_phrase(&t, &["aadha ghanta", "aadhe ghante", "half an hour", "half hour"]) {
        return Some(Duration::from_secs(1800));
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    let number = |w: &str| -> Option<u64> {
        w.parse().ok().or(match w {
            "ek" | "one" | "a" | "an" => Some(1),
            "do" | "two" => Some(2),
            "teen" | "three" => Some(3),
            "char" | "chaar" | "four" => Some(4),
            "paanch" | "panch" | "five" => Some(5),
            "das" | "ten" => Some(10),
            "pandrah" | "fifteen" => Some(15),
            "bees" | "twenty" => Some(20),
            "tees" | "thirty" => Some(30),
            _ => None,
        })
    };
    for pair in words.windows(2) {
        let Some(n) = number(pair[0]) else { continue };
        let unit = match pair[1] {
            "min" | "mins" | "minute" | "minutes" | "minat" | "minut" => 60,
            "ghanta" | "ghante" | "ghanton" | "hour" | "hours" | "hr" | "hrs" => 3600,
            "din" | "day" | "days" => 86_400,
            _ => continue,
        };
        return Some(Duration::from_secs((n * unit).max(60)));
    }
    has_phrase(&t, &["kal", "tomorrow"]).then(|| Duration::from_secs(86_400))
}

pub fn wants_ticket(text: &str) -> bool {
    has_phrase(&norm(text), &["ticket", "issue", "jira", "plane", "linear", "task bana", "task banao", "task create"])
}

/// "teams me", "discord pe", "google chat me": which chat platform the speaker named.
pub fn platform(text: &str) -> Option<&'static str> {
    let t = norm(text);
    [("slack", "slack"), ("teams", "teams"), ("google chat", "gchat"), ("gchat", "gchat"), ("discord", "discord")]
        .into_iter()
        .find(|(w, _)| t.contains(&format!(" {w} ")))
        .map(|(_, p)| p)
}

pub fn tracker_named(text: &str) -> Option<&'static str> {
    let t = norm(text);
    crate::trackers::KINDS.into_iter().find(|k| t.contains(&format!(" {k} ")))
}

pub fn project<'a>(text: &str, projects: &'a [Project]) -> Option<&'a Project> {
    let t = norm(text);
    projects.iter().find(|p| t.contains(&format!(" {} ", p.key.to_lowercase()))).or_else(|| best(text, projects, |p| &p.name))
}

/// "DEVOPS-12" (speech often gives "devops 12") when DEVOPS is a known project key.
pub fn ticket_key(text: &str, keys: &[&str]) -> Option<String> {
    let t = norm(text);
    let w: Vec<&str> = t.split_whitespace().collect();
    w.windows(2).find_map(|p| {
        let key = keys.iter().find(|k| k.eq_ignore_ascii_case(p[0]))?;
        p[1].parse::<u64>().ok().map(|n| format!("{key}-{n}"))
    })
}

/// "ye message …", "jo select kiya hai …": the message is the text selected on screen, not speech.
pub fn on_screen(text: &str) -> bool {
    has_phrase(&norm(text), &[
        "ye message", "yeh message", "is message", "ye wala message", "ye text", "yeh text", "is text", "ye para", "is para", "selected", "select kiya", "jo select",
        "highlighted", "screen pe", "screen par", "screen me", "screen mein", "this message", "this text", "this paragraph",
    ]) || copied(text)
}

/// "jo copy kiya hai": take the clipboard instead of the selection.
pub fn copied(text: &str) -> bool {
    has_phrase(&norm(text), &["copy kiya", "copied", "clipboard", "jo copy"])
}

pub fn urgent(text: &str) -> bool {
    has_phrase(&norm(text), &["urgent", "jaldi", "asap", "turant", "emergency", "critical", "abhi ke abhi"])
}

pub fn direct(text: &str) -> bool {
    has_phrase(&norm(text), &["dm", "personal", "direct", "private me", "seedha"])
}

/// The owner answering a task out loud.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Answer {
    Accept,
    Busy,
    Done,
}

pub fn answer(text: &str) -> Option<Answer> {
    let t = norm(text);
    if has_phrase(&t, &["ho gaya", "ho gya", "kar diya", "kar dia", "done", "complete", "completed", "finish", "finished"]) {
        Some(Answer::Done)
    } else if has_phrase(&t, &["busy", "baad me", "baad mein", "abhi nahi", "time nahi", "later", "nahi ho payega"]) {
        Some(Answer::Busy)
    } else if has_phrase(&t, &["haan", "han", "ok", "okay", "theek", "thik", "kar dunga", "kar dungi", "kar deta", "dekhta", "dekhti", "accept", "sure", "yes"]) {
        Some(Answer::Accept)
    } else {
        None
    }
}

#[derive(Debug, PartialEq)]
pub enum Reply {
    Send,
    Cancel,
    Other,
}

pub fn reply(text: &str) -> Reply {
    let t = norm(text);
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.len() > 5 {
        return Reply::Other;
    }
    let has = |ws: &[&str]| words.iter().any(|w| ws.contains(w));
    // cancel first: "mat bhejo" contains a send word
    if has(&["nahi", "nahin", "nai", "no", "cancel", "rehne", "mat", "ruko", "stop"]) {
        Reply::Cancel
    } else if has(&["haan", "han", "ha", "haa", "yes", "yeah", "ok", "okay", "theek", "thik", "bhej", "bhejo", "bhejdo", "send", "done"]) {
        Reply::Send
    } else {
        Reply::Other
    }
}

// ---- the message itself, pulled out by rules instead of a model ------------------------------

#[derive(Clone)]
struct Tok<'a> {
    /// as said, clause punctuation trimmed
    word: &'a str,
    /// lowercase letters and digits only
    low: String,
    /// the , . ; ! ? that closed the word
    end: Option<char>,
}

fn toks(line: &str) -> Vec<Tok<'_>> {
    const STOP: &str = ",.;!?";
    line.split_whitespace()
        .filter_map(|w| {
            let end = w.chars().last().filter(|c| STOP.contains(*c));
            let word = w.trim_matches(|c: char| STOP.contains(c) || "\"'“”‘’()".contains(c));
            let low: String = word.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
            (!low.is_empty()).then_some(Tok { word, low, end })
        })
        .collect()
}

fn is(t: &[Tok], i: usize, set: &[&str]) -> bool {
    t.get(i).is_some_and(|k| set.contains(&k.low.as_str()))
}

/// Words covered by the longest phrase matching at `i`.
fn at(t: &[Tok], i: usize, phrases: &[&str]) -> Option<usize> {
    phrases
        .iter()
        .map(|p| p.split(' ').collect::<Vec<_>>())
        .filter(|ws| ws.iter().enumerate().all(|(n, w)| t.get(i + n).is_some_and(|k| k.low == *w)))
        .map(|ws| ws.len())
        .max()
}

const POST: &[&str] = &["me", "mein", "mai", "main", "pe", "par"];
const LANGS: &[&str] = &["english", "hinglish", "hindi", "urdu"];
const SEND: &[&str] = &["bhejna", "bhejo", "bhej", "bhejdo", "do", "dena", "karo", "kar", "karna", "kardo", "likho", "likhna", "message", "msg", "bolo"];
const PLACES: &[&str] = &["group", "channel", "team", "space", "server", "chat"];
const EN_PLACES: &[&str] = &["group", "channel", "space", "server"];
const WALE: &[&str] = &["wale", "wala", "waale", "vale", "wali"];
const PLATFORMS: &[&str] = &["slack", "teams", "discord", "gchat"];
const DM: &[&str] = &["dm", "personal", "direct", "seedha"];
const TICKET_BACK: &[&str] = &["me", "mein", "pe", "par", "ek", "a", "new", "naya", "nayi", "create", "open", "raise", "make", "aur", "and", "jira", "linear", "plane"];
const TICKET_FWD: &[&str] = &["bana", "banao", "banado", "banana", "do", "dena", "de", "create", "karo", "kar", "kardo", "bhi", "open", "in", "on", "me", "mein", "pe", "par"];
const KEY_VERBS: &[&str] = &["add", "comment", "daal", "daalo", "dal", "likh", "likho", "kar", "karo", "kardo", "do", "de", "dena"];
const CUES: &[&str] = &["check", "follow", "followup", "yaad", "remind", "reminder", "puchna", "poochna", "puchhna"];
const UNITS: &[&str] = &["min", "mins", "minute", "minutes", "minat", "minut", "ghanta", "ghante", "ghanton", "hour", "hours", "hr", "hrs", "din", "day", "days"];
const NUMS: &[&str] = &["ek", "one", "a", "an", "do", "two", "teen", "three", "char", "chaar", "four", "paanch", "panch", "five", "das", "ten", "pandrah", "fifteen", "bees", "twenty", "tees", "thirty"];
const FOLLOW_WORDS: &[&str] = &["up", "karna", "kar", "karo", "lena", "le", "dilana", "dila", "do", "dena", "me", "mein", "baad", "in", "se", "ko", "mujhe", "karte", "rehna", "after", "him", "her", "them"];
const ESCALATE: &[&str] = &["escalate", "nahi kare to", "na kare to", "nahi kiya to", "jawab na de to", "reply na kare to", "nahi sune to", "if he doesnt", "if she doesnt", "if they dont", "otherwise tell"];
/// "Aman ko tag karke bolo ki …": what comes after is the message
const SAY: &[&str] = &[
    "tag karke bolo ki", "tag kar ke bolo ki", "tag karke bolo", "tag kar ke bolo", "tag karke", "tag kar ke", "tag kar do", "tag kardo", "tag karo",
    "bolo ki", "bol do ki", "bol dena ki", "bata do ki", "bata dena ki", "batao ki", "bolna ki", "kehna ki", "keh do ki", "kaho ki",
    "bolo", "bol do", "bol dena", "bata do", "bata dena", "batao", "bolna", "kehna", "keh do", "kaho", "puchho", "pucho", "poocho",
];
/// words that carry no message on their own
const FILLER: &[&str] = &[
    "ko", "me", "mein", "mai", "main", "pe", "par", "se", "ke", "ki", "ka", "aur", "and", "bhi", "to", "in", "the", "a", "nahi", "nahin", "haan", "ok", "okay",
    "jaao", "jao", "bhejo", "bhej", "do", "de", "dena", "karo", "kar", "karna", "kardo", "tag", "karke", "group", "channel", "team", "wale", "wala", "waale",
    "sabko", "sab", "sabhi", "log", "logo", "logon", "everyone", "everybody", "all", "please", "yaar", "bhai", "that", "tell", "ask", "it",
];
const EVERYONE: &[&str] = &["all", "sab", "sabhi", "sabko", "everyone", "everybody"];

/// Marks the routing words (language, platform, DM, channel, ticket) to drop. Spans never cross a comma.
fn cut_routing(t: &[Tok], names: &[String], keep: &mut [bool]) {
    let name = |i: usize| t.get(i).is_some_and(|k| names.contains(&k.low));
    let key = |i: usize| t.get(i).is_some_and(|k| names.iter().any(|n| k.low.strip_prefix(n.as_str()).is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))));
    let open = |j: usize| j > 0 && j <= t.len() && t[j - 1].end.is_none();
    let skip = |mut j: usize, set: &[&str], max: usize| {
        let s = j;
        while j < s + max && open(j) && is(t, j, set) {
            j += 1;
        }
        j
    };
    let mut i = 0;
    while i < t.len() {
        let mut a = i;
        let mut j = i;
        if is(t, i, LANGS) && open(i + 1) && is(t, i + 1, POST) {
            j = skip(i + 2, SEND, 2);
        } else if is(t, i, &["in"]) && open(i + 1) && is(t, i + 1, LANGS) {
            j = i + 2;
        } else if is(t, i, PLATFORMS) && open(i + 1) && is(t, i + 1, POST) {
            j = skip(i + 2, SEND, 2);
        } else if at(t, i, &["google chat"]).is_some() && open(i + 2) && is(t, i + 2, POST) {
            j = skip(i + 3, SEND, 2);
        } else if is(t, i, &["on", "in"]) && open(i + 1) && is(t, i + 1, PLATFORMS) {
            j = i + 2;
        } else if is(t, i, DM) && open(i + 1) && (is(t, i + 1, POST) || is(t, i + 1, SEND)) {
            j = skip(skip(i + 1, POST, 1), SEND, 2);
        } else if let Some(n) = at(t, i, &["as a dm", "in a dm", "via dm", "in dm", "as dm"]) {
            j = i + n;
        } else if key(i) || (name(i) && open(i + 1) && t.get(i + 1).is_some_and(|k| k.low.bytes().all(|b| b.is_ascii_digit()))) {
            // "DEVOPS-12 me add kar do"
            j = skip(skip(if key(i) { i + 1 } else { i + 2 }, POST, 1), KEY_VERBS, 3);
            if i > 0 && open(i) && is(t, i - 1, &["on", "to", "in"]) {
                a = i - 1;
            }
        } else if is(t, i, &["ticket", "tickets"]) || (is(t, i, &["task", "issue"]) && is(t, i + 1, &["bana", "banao", "banado", "create", "open"])) {
            while a > 0 && keep[a - 1] && open(a) && (name(a - 1) || is(t, a - 1, TICKET_BACK)) {
                a -= 1;
            }
            j = i + 1;
            while open(j) && (is(t, j, TICKET_FWD) || name(j)) {
                j += 1;
            }
        } else if name(i) || is(t, i, PLACES) {
            // "devops me", "acme wale group me", "general channel pe"
            let mut k = i;
            while open(k + 1) && name(k + 1) && name(k) {
                k += 1;
            }
            k += 1;
            if open(k) && is(t, k, WALE) {
                k += 1;
            }
            if open(k) && is(t, k, PLACES) && !is(t, k - 1, PLACES) {
                k += 1;
            }
            if open(k) && is(t, k, POST) {
                j = skip(k + 1, SEND, 2);
            }
        } else if is(t, i, &["in", "on"]) && open(i + 1) {
            // "in the backend channel", "in devops"
            let s = if is(t, i + 1, &["the"]) { i + 2 } else { i + 1 };
            let mut k = s;
            while open(k) && name(k) {
                k += 1;
            }
            if let Some(p) = (s..(s + 4).min(t.len())).take_while(|&p| p == s || open(p)).find(|&p| is(t, p, EN_PLACES)) {
                j = p + 1;
            } else if k > s && open(s) {
                j = k;
            }
        }
        if j > i {
            keep[a..j].iter_mut().for_each(|k| *k = false);
            i = j;
        } else {
            i += 1;
        }
    }
}

/// "2 ghante me check karna", "follow up in 30 minutes": dropped only when both a cue and a time
/// are in the clause, the same test `follow_up` uses.
fn cut_follow_up(t: &[Tok], keep: &mut [bool], s: usize, e: usize) {
    let Some(c) = (s..e).find(|&i| is(t, i, CUES)) else { return };
    let num = |i: usize| t.get(i).is_some_and(|k| k.low.parse::<u64>().is_ok() || NUMS.contains(&k.low.as_str()));
    let mut times = vec![];
    for i in s..e {
        if let Some(n) = at(t, i, &["aadhe ghante", "aadha ghanta", "half an hour", "half hour"]) {
            times.push((i, i + n));
        } else if num(i) && i + 1 < e && is(t, i + 1, UNITS) {
            times.push((i, i + 2));
        } else if is(t, i, &["kal", "tomorrow"]) {
            times.push((i, i + 1));
        }
    }
    let Some(&(ts, te)) = times.iter().min_by_key(|(a, b)| if *b <= c { c - b } else { a.saturating_sub(c) }) else { return };
    let (mut a, mut b) = (ts.min(c), te.max(c + 1));
    while b < e && is(t, b, FOLLOW_WORDS) {
        b += 1;
    }
    while a > s && is(t, a - 1, &["aur", "and", "phir", "then"]) {
        a -= 1;
    }
    keep[a..b].iter_mut().for_each(|k| *k = false);
}

fn contentful(w: &[Tok], names: &[String]) -> bool {
    w.iter().any(|k| !FILLER.contains(&k.low.as_str()) && !names.contains(&k.low))
}

#[derive(PartialEq)]
enum Form {
    Plain,
    /// "ask Rahul to review": "Please review"
    Ask,
    /// "tell Aman that his PR is merged": "Your PR is merged"
    Tell,
}

/// One clause with routing already removed: drops "Aman ko bolo", "tell Rahul to", and fixes the verb.
fn clause(w: &[Tok], names: &[String]) -> Option<String> {
    let mut msg = w.to_vec();
    let (mut form, mut before) = (Form::Plain, false);
    if let Some((i, n)) = (0..w.len()).find_map(|i| at(w, i, SAY).map(|n| (i, n))) {
        if contentful(&w[i + n..], names) {
            msg = w[i + n..].to_vec();
        } else {
            msg = w[..i].to_vec();
            before = true;
        }
    } else if let Some(i) = (0..w.len()).find(|&i| is(w, i, &["tell", "ask", "let"])) {
        if let Some(k) = (i + 1..w.len()).find(|&k| is(w, k, &["to", "that", "know"])) {
            let k = if is(w, k, &["know"]) && is(w, k + 1, &["that"]) { k + 1 } else { k };
            if contentful(&w[k + 1..], names) {
                form = if w[k].low == "to" { Form::Ask } else { Form::Tell };
                msg = w[k + 1..].to_vec();
            }
        }
    }
    // "Aman ko" / "sabko" left at either end
    loop {
        match msg.last().map(|k| k.low.as_str()) {
            Some("ko") => {
                msg.pop();
                while msg.last().is_some_and(|k| names.contains(&k.low) || EVERYONE.contains(&k.low.as_str())) {
                    msg.pop();
                }
            }
            Some("aur" | "and" | "ki" | "sabko") => {
                msg.pop();
            }
            _ => break,
        }
    }
    let lead = msg.iter().take_while(|k| names.contains(&k.low) || EVERYONE.contains(&k.low.as_str())).count();
    if is(&msg, lead, &["ko"]) {
        msg.drain(..=lead);
    }
    while is(&msg, 0, &["ki", "that", "ko", "aur", "and", "sabko"]) {
        msg.remove(0);
    }
    if !contentful(&msg, names) {
        return None;
    }
    let mut words: Vec<String> = msg.iter().map(|k| k.word.to_string()).collect();
    match form {
        Form::Tell => {
            for n in 0..words.len() {
                let to = match words[n].to_lowercase().as_str() {
                    "he" | "she" | "him" => "you",
                    "his" | "her" => "your",
                    "himself" | "herself" => "yourself",
                    "is" if n > 0 && words[n - 1] == "you" => "are",
                    "has" if n > 0 && words[n - 1] == "you" => "have",
                    "was" if n > 0 && words[n - 1] == "you" => "were",
                    _ => continue,
                };
                words[n] = to.into();
            }
        }
        Form::Ask if !words[0].eq_ignore_ascii_case("please") => words.insert(0, "please".into()),
        Form::Ask => {}
        Form::Plain if words.len() > 1 => {
            // "kar de" / "deploy kare" / "deploy karne ko bolo": say it as the ask itself
            let last = words.last_mut().unwrap();
            let fixed = match last.to_lowercase().as_str() {
                "de" => Some("do".to_string()),
                "le" => Some("lo".into()),
                "kare" | "karne" if before || last.eq_ignore_ascii_case("kare") => Some("karo".into()),
                "karde" => Some("kar do".into()),
                "dene" if before => Some("do".into()),
                "lene" if before => Some("lo".into()),
                l if before && l.len() >= 5 && l.ends_with("ne") => Some(format!("{}o", &l[..l.len() - 2])),
                _ => None,
            };
            if let Some(f) = fixed {
                *last = f;
            }
        }
        Form::Plain => {}
    }
    Some(words.join(" "))
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn turn_message(turn: &str, names: &[String]) -> Option<String> {
    let mut t = toks(turn);
    // the escalation part says who to tell, never what
    if let Some(i) = (0..t.len()).find(|&i| at(&t, i, ESCALATE).is_some()) {
        t.truncate(i);
    }
    let mut keep = vec![true; t.len()];
    cut_routing(&t, names, &mut keep);
    let (mut out, mut end, mut s) = (vec![], '.', 0);
    for e in 1..=t.len() {
        if e < t.len() && t[e - 1].end.is_none() {
            continue;
        }
        cut_follow_up(&t, &mut keep, s, e);
        let words: Vec<Tok> = (s..e).filter(|&i| keep[i]).map(|i| t[i].clone()).collect();
        if let Some(c) = clause(&words, names) {
            out.push(c);
            end = match t[e - 1].end {
                Some(c @ ('?' | '!')) => c,
                _ => '.',
            };
        }
        s = e;
    }
    (!out.is_empty()).then(|| format!("{}{end}", capitalize(&out.join(", "))))
}

/// The message to send, in the speaker's own words with routing removed, or None if nothing was
/// said yet. `names` are the people, channels and projects the router knows, so "devops me" is
/// routing and "devops pipeline" stays. The newest turn that carries a message wins, so a
/// correction ("nahi, Rahul ko") keeps the message from before.
pub fn message(said: &str, names: &[&str]) -> Option<String> {
    let names: Vec<String> = names.iter().flat_map(|n| parts(n)).collect();
    said.lines().rev().find_map(|turn| turn_message(turn, &names))
}

/// A ticket title from the message: its first eight words.
pub fn title(message: &str) -> String {
    let m = message.trim_end_matches(['.', '!', '?']);
    let m = m.strip_prefix("Please ").or_else(|| m.strip_prefix("please ")).unwrap_or(m);
    capitalize(m.split_whitespace().take(8).collect::<Vec<_>>().join(" ").trim_end_matches(','))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(n: &str) -> crate::chat::Channel { crate::chat::Channel { id: n.into(), name: n.into() } }
    fn us(n: &str) -> User { User { id: n.into(), name: n.into(), email: String::new() } }

    #[test]
    fn routes() {
        let chans = [ch("general"), ch("acme-team"), ch("devops")];
        let people = [us("Abhinav Sharma"), us("Aman Gupta")];
        assert_eq!(channel("Acme wale group me", &chans).unwrap().name, "acme-team");
        assert_eq!(channel("devops group me Aman ko bolo", &chans).unwrap().name, "devops");
        assert!(channel("Abhinav ko bolo ki kaam ho gaya", &chans).is_none(), "never guesses a channel");
        assert_eq!(user("Abhinav ko tag karke bolo", &people).unwrap().name, "Abhinav Sharma");
        assert!(user("group me bhejo", &people).is_none());
        assert_eq!(language("English me bhejna"), Some("en"));
        assert_eq!(language("isko Urdu mein karo"), Some("ur"));
        assert_eq!(language("send it in hindi"), Some("hi"));
        assert_eq!(language("english ki class kab hai"), None);
        assert_eq!(reply("Haan bhej do"), Reply::Send);
        assert_eq!(reply("nahi mat bhejo"), Reply::Cancel);
        assert_eq!(reply("English me karo"), Reply::Other);
    }

    #[test]
    fn handoffs() {
        let people = [us("Abhinav Sharma"), us("Rahul Verma")];
        let (head, tail) = split_escalation("Abhinav ko bolo staging deploy kare, 2 ghante me check karna, nahi kare to Rahul ko batana");
        assert_eq!(user(&head, &people).unwrap().name, "Abhinav Sharma");
        assert_eq!(user(&tail.unwrap(), &people).unwrap().name, "Rahul Verma");
        assert!(split_escalation("Abhinav ko bolo deploy kare").1.is_none());

        assert_eq!(follow_up("2 ghante me check karna"), Some(Duration::from_secs(7200)));
        assert_eq!(follow_up("follow up in 30 minutes"), Some(Duration::from_secs(1800)));
        assert_eq!(follow_up("aadhe ghante baad yaad dilana"), Some(Duration::from_secs(1800)));
        assert_eq!(follow_up("kal puchna"), Some(Duration::from_secs(86_400)));
        assert_eq!(follow_up("2 ghante me deploy karna"), None, "no cue, it's the message");

        let projects = [Project { id: "1".into(), key: "DEVOPS".into(), name: "Platform DevOps".into() }, Project { id: "2".into(), key: "APP".into(), name: "Mobile App".into() }];
        assert!(wants_ticket("devops me ticket bana do"));
        assert!(!wants_ticket("Abhinav ko bolo kaam ho gaya"));
        assert_eq!(project("devops me ticket bana do", &projects).unwrap().key, "DEVOPS");
        assert_eq!(project("mobile wale project me", &projects).unwrap().key, "APP");
        assert_eq!(tracker_named("jira me ticket"), Some("jira"));
        assert_eq!(ticket_key("DEVOPS-12 me add kar do", &["DEVOPS", "APP"]), Some("DEVOPS-12".into()));
        assert_eq!(ticket_key("devops 12 pe comment", &["DEVOPS"]), Some("DEVOPS-12".into()));
        assert_eq!(ticket_key("meeting 5 baje", &["DEVOPS"]), None);
        assert!(urgent("jaldi karo"));
        assert_eq!(platform("teams me engineering channel me bhejo"), Some("teams"));
        assert_eq!(platform("google chat pe bolo"), Some("gchat"));
        assert_eq!(platform("Abhinav ko bolo"), None);

        assert_eq!(answer("haan kar dunga 5 baje tak"), Some(Answer::Accept));
        assert_eq!(answer("abhi busy hoon"), Some(Answer::Busy));
        assert_eq!(answer("ho gaya deploy"), Some(Answer::Done));
        assert_eq!(answer("staging kaunsa"), None);
    }

    fn users<'a>(text: &str, people: &'a [User]) -> Vec<&'a User> {
        top(text, people, |u| u.name.as_str())
    }

    #[test]
    fn asks_when_unsure() {
        let people = [us("Abhinav Sharma"), us("Abhinav Gupta"), us("Aman Verma")];
        assert_eq!(users("Abhinav ko tag kardo", &people).len(), 2, "two Abhinavs: ask");
        assert_eq!(users("Abhinav Gupta ko tag kardo", &people)[0].name, "Abhinav Gupta");
        assert!(users("group me bhejo", &people).is_empty());

        assert!(everyone("@all ko bolo standup 10 baje"));
        assert!(everyone("sabko bata do ki deploy ho gaya"));
        assert!(!everyone("devops channel me Aman ko bolo"));
        assert!(!everyone("Abhinav ko bolo"));
        assert!(everyone("devops channel me sabko bolo"));
        assert!(!everyone("Aman ko bolo all good hai"));

        let opts: Vec<String> = ["acme-team", "devops", "DM"].map(String::from).to_vec();
        assert_eq!(pick("devops wala", &opts), Some(1));
        assert_eq!(pick("pehla", &opts), Some(0));
        assert_eq!(pick("second one", &opts), Some(1));
        assert_eq!(pick("3", &opts), Some(2));
        assert_eq!(pick("do", &opts), Some(1));
        assert_eq!(pick("DM me bhejo", &opts), Some(2));
        assert_eq!(pick("staging deploy kar do yaar", &opts), None, "a new request, not an answer");
        assert_eq!(pick("paanchva", &opts), None);
        let names: Vec<String> = ["Abhinav Sharma", "Abhinav Gupta"].map(String::from).to_vec();
        assert_eq!(pick("Gupta", &names), Some(1));
        assert_eq!(pick("Abhinav", &names), None, "still ambiguous");
    }

    const NAMES: &[&str] = &["Priya Singh", "Aman Gupta", "Rahul Verma", "Abhinav Sharma", "general", "devops", "backend", "acme-team", "Platform DevOps", "DEVOPS"];

    #[test]
    fn message_without_a_model() {
        let m = |s: &str| message(s, NAMES);
        let cases: &[(&str, Option<&str>)] = &[
            // the four examples the model was taught with
            ("Priya ko bolo ki kal ki meeting cancel hai, general group me", Some("Kal ki meeting cancel hai.")),
            ("devops group me jaao", None),
            ("tell Rahul in the backend channel to review my PR, in English", Some("Please review my PR.")),
            ("Aman ko bolo staging deploy kar de, 2 ghante me check karna, nahi kare to Rahul ko batana, devops me ticket bana do", Some("Staging deploy kar do.")),
            // speech often has no commas
            ("Aman ko bolo staging deploy kar de 2 ghante me check karna nahi kare to Rahul ko batana", Some("Staging deploy kar do.")),
            ("Abhinav ko tag karke bolo ki build fail ho raha hai", Some("Build fail ho raha hai.")),
            ("sabko bata do ki deploy ho gaya", Some("Deploy ho gaya.")),
            ("@all ko bolo standup 10 baje", Some("Standup 10 baje.")),
            ("staging deploy kar do, Aman ko bolo", Some("Staging deploy kar do.")),
            ("Aman ko staging deploy karne ko bolo", Some("Staging deploy karo.")),
            ("tell Aman that his PR is merged", Some("Your PR is merged.")),
            ("ask Rahul to check the logs, follow up in 30 minutes", Some("Please check the logs.")),
            ("Priya ko DM me bolo ki report bhej de", Some("Report bhej do.")),
            ("devops me ticket bana do, Aman ko bolo login page fix kar de, urgent hai", Some("Login page fix kar do, urgent hai.")),
            ("Aman ko bolo devops pipeline fix kar de", Some("Devops pipeline fix kar do.")),
            ("Aman ko bolo team meeting 4 baje hai", Some("Team meeting 4 baje hai.")),
            ("Rahul ko bolo kal ki meeting 5 baje hai, kal puchna", Some("Kal ki meeting 5 baje hai.")),
            ("Aman ko bolo 2 ghante me deploy karna", Some("2 ghante me deploy karna.")),
            ("Aman ko bolo kya PR merge ho gaya?", Some("Kya PR merge ho gaya?")),
            ("DEVOPS-12 me add kar do ki fix staging pe hai", Some("Fix staging pe hai.")),
            ("teams me general channel me sabko bolo office kal band hai", Some("Office kal band hai.")),
            ("Rahul ko bolo let me know when it's done", Some("Let me know when it's done.")),
            ("English me bhejna", None),
            ("nahi, Rahul ko", None),
            ("devops", None),
            // a correction keeps the earlier message
            ("Aman ko bolo staging deploy kar de\nnahi, Rahul ko", Some("Staging deploy kar do.")),
            // an answer to "Kya bolna hai?"
            ("Aman ko bolo\nserver restart kar do", Some("Server restart kar do.")),
        ];
        let failed: Vec<String> = cases.iter().filter(|(s, want)| m(s).as_deref() != *want).map(|(s, want)| format!("{s:?}: got {:?}, want {want:?}", m(s))).collect();
        assert!(failed.is_empty(), "{} of {} wrong:\n{}", failed.len(), cases.len(), failed.join("\n"));

        assert!(on_screen("ye message ticket bana ke DEVOPS me Anubhav ko assign kar do"));
        assert!(on_screen("jo select kiya hai wo Aman ko bhej do"));
        assert!(on_screen("jo copy kiya hai wo devops me bhejo") && copied("jo copy kiya hai wo devops me bhejo"));
        assert!(!on_screen("Aman ko bolo staging deploy kar de"));
        assert!(!copied("ye message Aman ko bhejo"));

        assert_eq!(title("Staging deploy kar do."), "Staging deploy kar do");
        assert_eq!(title("Please review my PR."), "Review my PR");
        assert_eq!(title("Login page fix kar do, urgent hai, aaj hi chahiye sabko."), "Login page fix kar do, urgent hai, aaj");
    }
}
