//! The log of what programs asked of the BIOS and it does not know. It is for
//! people, so it is not part of a save state.

use std::fmt;

/// Different requests that are kept. Those after them are only counted.
const MOST: usize = 256;

/// A request the BIOS does not know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The address it was made through, `A0h`, `B0h` or `C0h`, or 0 for a system
    /// call.
    pub table: u32,
    pub number: u32,
    /// The first four arguments of the first time.
    pub arguments: [u32; 4],
    pub times: u64,
}

/// Every unknown request since the console was made, in the order of their first
/// time. As text it is what a player can copy into a report.
#[derive(Default)]
pub struct Requests {
    /// The number of the game, such as `SLES-12345`. A plain program has none, and
    /// there is no disc drive yet to read one from.
    game: Option<String>,
    list: Vec<Request>,
    not_listed: u64,
}

impl Requests {
    pub(crate) fn add(&mut self, table: u32, number: u32, arguments: [u32; 4]) {
        let same = |known: &&mut Request| known.table == table && known.number == number;
        if let Some(known) = self.list.iter_mut().find(same) {
            known.times += 1;
        } else if self.list.len() < MOST {
            self.list.push(Request { table, number, arguments, times: 1 });
        } else {
            self.not_listed += 1;
        }
    }

    pub fn list(&self) -> &[Request] {
        &self.list
    }
}

impl fmt::Display for Requests {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Game: {}", self.game.as_deref().unwrap_or("none"))?;
        for Request { table, number, arguments: [a, b, c, d], times } in &self.list {
            match table {
                0 => write!(f, "system call {number:02X}h")?,
                _ => write!(f, "{table:02X}h function {number:02X}h")?,
            }
            writeln!(f, ", times: {times}, first with {a:08X}h {b:08X}h {c:08X}h {d:08X}h")?;
        }
        if self.not_listed != 0 {
            writeln!(f, "not listed: {}", self.not_listed)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_request_is_listed_once_with_its_first_arguments() {
        let mut requests = Requests::default();
        assert_eq!(requests.to_string(), "Game: none\n");
        requests.add(0xA0, 0x5B, [1, 2, 3, 4]);
        requests.add(0xB0, 0x5B, [0; 4]);
        requests.add(0xA0, 0x5B, [9; 4]);
        requests.add(0, 7, [7, 0, 0, 0]);
        requests.game = Some("SLES-12345".into());
        assert_eq!(
            requests.to_string(),
            "Game: SLES-12345\n\
             A0h function 5Bh, times: 2, first with 00000001h 00000002h 00000003h 00000004h\n\
             B0h function 5Bh, times: 1, first with 00000000h 00000000h 00000000h 00000000h\n\
             system call 07h, times: 1, first with 00000007h 00000000h 00000000h 00000000h\n"
        );
    }

    #[test]
    fn the_log_has_an_end() {
        let mut requests = Requests::default();
        for number in 0..MOST as u32 + 10 {
            requests.add(0xC0, number, [0; 4]);
        }
        requests.add(0xC0, 0, [0; 4]);
        assert_eq!((requests.list().len(), requests.not_listed), (MOST, 10));
        assert_eq!(requests.list()[0].times, 2);
        assert!(requests.to_string().ends_with("not listed: 10\n"));
    }
}
