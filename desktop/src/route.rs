//! Deterministic routing: who, where, which language, yes/no. Runs in microseconds and never
//! invents a channel the speaker didn't say, which a small LLM does.

use crate::chat::{Channel, User};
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

fn best<'a, T>(text: &str, items: &'a [T], name: impl Fn(&T) -> &str) -> Option<&'a T> {
    let t = norm(text);
    items
        .iter()
        .map(|it| (parts(name(it)).iter().filter(|p| t.contains(&format!(" {p} "))).count(), it))
        .filter(|(score, _)| *score > 0)
        // ponytail: ties go to the first listed; ask "kaun sa?" when two people share a first name.
        .fold(None, |acc: Option<(usize, &T)>, x| match acc { Some(a) if a.0 >= x.0 => Some(a), _ => Some(x) })
        .map(|(_, it)| it)
}

pub fn channel<'a>(text: &str, channels: &'a [Channel]) -> Option<&'a Channel> {
    best(text, channels, |c| &c.name)
}

pub fn user<'a>(text: &str, users: &'a [User]) -> Option<&'a User> {
    best(text, users, |u| &u.name)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(n: &str) -> Channel { Channel { id: n.into(), name: n.into() } }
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
}
