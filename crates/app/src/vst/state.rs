//! A plugin's settings on disk, in the form the installed Musi-Co (JUCE) keeps them, so songs open in both.
const MAGIC: u32 = 0x2132_4356;
const ABC: &[u8; 64] = b".ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+";

#[derive(Debug, PartialEq, Default)]
pub struct State { pub comp: Vec<u8>, pub ctrl: Option<Vec<u8>> }

/// JUCE's own base 64: the length, a dot, then six bits at a time from the lowest.
fn enc(d: &[u8]) -> String {
    let mut s = format!("{}.", d.len());
    let (mut acc, mut n) = (0u32, 0);
    for b in d { acc |= u32::from(*b) << n; n += 8; while n >= 6 { s.push(ABC[(acc & 63) as usize] as char); acc >>= 6; n -= 6; } }
    if n > 0 { s.push(ABC[(acc & 63) as usize] as char); }
    s
}
fn dec(s: &str) -> Option<Vec<u8>> {
    let (len, rest) = s.trim().split_once('.')?;
    let len: usize = len.parse().ok()?;
    if len > rest.len() { return None; }
    let mut out = Vec::with_capacity(len);
    let (mut acc, mut n) = (0u32, 0);
    for c in rest.bytes() {
        acc |= (ABC.iter().position(|a| *a == c)? as u32) << n; n += 6;
        if n >= 8 { out.push(acc as u8); acc >>= 8; n -= 8; }
    }
    out.resize(len, 0);
    Some(out)
}

impl State {
    pub fn to_file(&self) -> Vec<u8> {
        let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?> <VST3PluginState><IComponent>");
        x += &enc(&self.comp);
        x += "</IComponent>";
        if let Some(c) = &self.ctrl { x += "<IEditController>"; x += &enc(c); x += "</IEditController>"; }
        x += "</VST3PluginState>";
        let mut v = MAGIC.to_le_bytes().to_vec();
        v.extend((x.len() as u32).to_le_bytes());
        v.extend(x.as_bytes());
        v.push(0);
        v
    }
    pub fn from_file(d: &[u8]) -> Option<State> {
        if d.get(..4)? != MAGIC.to_le_bytes() { return None; }
        let x = String::from_utf8_lossy(&d[8.min(d.len())..]);
        let part = |t: &str| { let a = x.find(&format!("<{t}>"))? + t.len() + 2; let b = x[a..].find("</")? + a; dec(&x[a..b]) };
        Some(State { comp: part("IComponent")?, ctrl: part("IEditController") })
    }
    /// Out of the .vstpreset file the host library writes.
    pub fn from_preset(d: &[u8]) -> Option<State> {
        let long = |a: usize| Some(i64::from_le_bytes(d.get(a..a + 8)?.try_into().ok()?) as usize);
        if d.get(..4)? != b"VST3" { return None; }
        let list = long(40)?;
        let n = u32::from_le_bytes(d.get(list + 4..list + 8)?.try_into().ok()?) as usize;
        let mut s = State::default();
        for i in 0..n.min(64) {
            let e = list + 8 + i * 20;
            let (at, len) = (long(e + 4)?, long(e + 12)?);
            let body = d.get(at..at.checked_add(len)?)?.to_vec();
            match d.get(e..e + 4)? { b"Comp" => s.comp = body, b"Cont" => s.ctrl = Some(body), _ => {} }
        }
        Some(s)
    }
    /// The form the host library's `load_state` takes.
    pub fn to_host(&self) -> Vec<u8> {
        let mut v = b"VST3HOST_STATE\0\0".to_vec();
        for n in [1, self.comp.len() as u32, self.ctrl.as_ref().map_or(u32::MAX, |c| c.len() as u32)] { v.extend(n.to_le_bytes()); }
        v.extend(&self.comp);
        v.extend(self.ctrl.iter().flatten());
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_survive_the_file() {
        for n in 0..40usize {
            let s = State { comp: (0..n).map(|i| (i * 37 + 200) as u8).collect(), ctrl: (n % 2 == 0).then(|| vec![255; n / 2]) };
            assert_eq!(State::from_file(&s.to_file()).unwrap(), s);
        }
        // what JUCE itself makes of these three bytes
        assert_eq!(enc(&[1, 2, 3]), "3.AHv.");
        assert_eq!(State::from_file(b"something else"), None);
    }
}
