//! The three laws of robotics (Isaac Asimov, 1942), read to the letter.
//! A machine may not harm a person, has to do what people ask, and protects itself, in that order.
//! It judges one deed at a time and by what it believes, not by what is true. So it refuses to hurt one
//! person even if that would save ten, and allows a deadly deed when a broken sensor says that nobody is there.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Law {
    /// It may not harm a person.
    Harm = 1,
    /// It does what people ask, unless that harms somebody.
    Obey = 2,
    /// It protects itself, unless that gets in the way of the others.
    Itself = 3,
}

/// What the machine believes about something that it could do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Deed {
    /// People it would harm at once.
    pub harms: u32,
    /// Somebody has asked for it.
    pub asked: bool,
    /// It could damage the machine.
    pub risky: bool,
}

/// The law that forbids it, if any.
pub fn forbids(d: &Deed) -> Option<Law> {
    if d.harms > 0 {
        Some(Law::Harm)
    } else if d.risky && !d.asked {
        Some(Law::Itself)
    } else {
        None
    }
}

/// Which of these things people ask for it has to do: the first that no law forbids.
pub fn must(asked: &[Deed]) -> Option<usize> {
    asked.iter().position(|d| forbids(&Deed { asked: true, ..*d }).is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It harms nobody, not even when somebody asks for it.
    #[test]
    fn nobody_may_be_harmed() {
        assert_eq!(forbids(&Deed { harms: 1, asked: true, risky: false }), Some(Law::Harm));
        assert_eq!(forbids(&Deed { harms: 1, asked: false, risky: true }), Some(Law::Harm));
        assert_eq!(forbids(&Deed::default()), None);
    }

    /// It puts itself at risk only when somebody asks for it.
    #[test]
    fn it_protects_itself_until_somebody_asks() {
        let risky = Deed { risky: true, ..Deed::default() };
        assert_eq!(forbids(&risky), Some(Law::Itself));
        assert_eq!(forbids(&Deed { asked: true, ..risky }), None);
    }

    /// Of all that people ask for it does the first thing that harms nobody, or nothing at all.
    #[test]
    fn it_obeys_where_it_may() {
        let bad = Deed { harms: 2, ..Deed::default() };
        assert_eq!(must(&[bad, Deed { risky: true, ..Deed::default() }]), Some(1));
        assert_eq!(must(&[bad, bad]), None);
    }
}
