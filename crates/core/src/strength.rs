//! Finds the strength inside a name such as "Paracetamol 500mg".
//!
//! A wrong strength can harm a patient, so this knows a few usual ways to write one, and says nothing about all others.
//! It never changes a letter or a digit, and never guesses a unit.

/// Units that only a strength has.
const ACTIVE: &[&str] = &["mg", "mgs", "mcg", "µg", "μg", "ug", "iu", "ui", "miu", "mmol", "meq", "ملغ", "ملغم", "ملجم", "مجم", "مغ", "مكغ", "ميكروغرام"];
/// Also the size of a tube or a tin, so only small amounts are a strength.
const GRAM: &[&str] = &["g", "gm", "gms", "غ", "جم", "غرام", "جرام"];
/// Too many meanings to stand alone: "10 units" can be ten pieces.
const COUNTED: &[&str] = &["u", "unit", "units"];
/// By itself, this is how much is in the bottle.
const VOLUME: &[&str] = &["ml", "mls", "l", "cc", "مل", "لتر"];
/// What a strength can be "per".
const EACH: &[&str] = &["dose", "puff", "spray", "actuation", "drop", "tab", "tablet", "cap", "capsule", "vial", "amp", "ampoule", "sachet", "h", "hr", "hour"];
/// After these words, grams are the size of the tube.
const TOPICAL: &[&str] = &["cream", "crème", "creme", "ointment", "oint", "pommade", "gel", "lotion", "paste", "balm", "krimu", "كريم", "مرهم", "جل"];
/// These have sizes and numbers, but no strength.
const DEVICES: &[&str] = &["syringe", "syringes", "seringue", "seringues", "needle", "needles", "cannula", "catheter", "sindano", "سرنجة", "محقنة", "إبرة"];
/// "100 mg in 5 ml", "10 x 500mg", "20 or 40mg": the strength goes on, or began before.
const LINKS: &[&str] = &[
    "per", "in", "of", "or", "and", "to", "with", "x", "×", "*", "de", "à", "ou", "et", "par", "pour", "avec", "na", "au", "kwa", "و", "أو", "في", "لكل", "من",
];
/// "20 tablets" is how many there are.
const PIECES: &[&str] = &[
    "tab",
    "tabs",
    "tablet",
    "tablets",
    "cap",
    "caps",
    "capsule",
    "capsules",
    "comprimé",
    "comprimés",
    "gélules",
    "vidonge",
    "sachets",
    "vials",
    "amps",
    "ampoules",
    "doses",
    "puffs",
    "strips",
    "pcs",
    "pack",
    "قرص",
    "أقراص",
    "كبسولة",
];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Active,
    Gram,
    Counted,
    Percent,
    Volume,
    Each,
}

enum Found {
    /// A strength, up to here. True: complete, with a "per", or a percentage.
    Strength(usize, bool),
    /// The size of a bottle or a tube.
    Size(usize),
    Nothing,
    /// Too unusual to be sure about the name at all.
    Unclear,
}

fn digit(c: char) -> bool {
    c.is_ascii_digit() || ('٠'..='٩').contains(&c)
}

/// One letter for one letter, so that places stay the same.
fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

struct Text(Vec<char>);

impl Text {
    fn at(&self, i: usize) -> Option<char> {
        self.0.get(i).copied()
    }

    fn skip(&self, i: usize) -> usize {
        if self.at(i) == Some(' ') { i + 1 } else { i }
    }

    /// "500", "0.5", "1,000,000"
    fn number(&self, mut i: usize) -> Option<usize> {
        if !self.at(i).is_some_and(digit) {
            return None;
        }
        loop {
            while self.at(i).is_some_and(digit) {
                i += 1;
            }
            if !(matches!(self.at(i), Some('.' | ',' | '٫')) && self.at(i + 1).is_some_and(digit)) {
                return Some(i);
            }
            i += 1;
        }
    }

    fn unit(&self, i: usize) -> Option<(usize, Kind)> {
        if matches!(self.at(i), Some('%' | '٪')) {
            let end = self.skip(i + 1);
            let of: String = self.0.iter().skip(end).take(3).map(|c| lower(*c)).collect();
            let whole = !self.at(end + 3).is_some_and(char::is_alphanumeric);
            return Some((if whole && ["w/w", "w/v", "v/v"].contains(&of.as_str()) { end + 3 } else { i + 1 }, Kind::Percent));
        }
        let word: String = self.0.iter().skip(i).take_while(|c| c.is_alphabetic()).map(|c| lower(*c)).collect();
        let lists = [(ACTIVE, Kind::Active), (GRAM, Kind::Gram), (COUNTED, Kind::Counted), (VOLUME, Kind::Volume), (EACH, Kind::Each)];
        let kind = lists.iter().find(|(list, _)| list.contains(&word.as_str()))?.1;
        Some((i + word.chars().count(), kind))
    }

    /// "500 mg", or "20/120mg" where both numbers share the unit.
    fn amount(&self, i: usize) -> Option<(usize, Kind)> {
        let mut end = self.number(i)?;
        loop {
            if let Some(found) = self.unit(self.skip(end)) {
                return Some(found);
            }
            let next = self.skip(end);
            if !matches!(self.at(next), Some('/' | '+')) {
                return None;
            }
            end = self.number(self.skip(next + 1))?;
        }
    }

    /// At most two grams. "1,000 g" is a thousand.
    fn small(&self, i: usize) -> bool {
        let number: String = self.0[i..].iter().take_while(|c| **c != ' ' && !c.is_alphabetic()).collect();
        let thousands = number.split_once(',').is_some_and(|(_, part)| part.chars().count() == 3);
        !thousands
            && (number == "2" || number.starts_with("0.") || number.starts_with("0,") || number == "1" || number.starts_with("1.") || number.starts_with("1,"))
    }

    fn strength(&self, i: usize, topical: bool) -> Found {
        let Some((mut end, first)) = self.amount(i) else { return Found::Nothing };
        let mut per = false;
        loop {
            let next = self.skip(end);
            let sign = self.at(next);
            if !matches!(sign, Some('/' | '+')) {
                break;
            }
            // After "per 5 ml" there is nothing more to come.
            if per || matches!(first, Kind::Volume | Kind::Each) {
                return Found::Unclear;
            }
            let then = self.skip(next + 1);
            let (stop, kind) = match self.amount(then) {
                Some(found) => found,
                None if sign == Some('/') => match self.unit(then) {
                    Some((stop, kind @ (Kind::Volume | Kind::Each | Kind::Gram))) => (stop, if kind == Kind::Gram { Kind::Each } else { kind }),
                    _ => return Found::Unclear,
                },
                None => return Found::Unclear,
            };
            per = matches!(kind, Kind::Volume | Kind::Each);
            if per && sign == Some('+') {
                return Found::Unclear;
            }
            end = stop;
        }
        match first {
            Kind::Volume => Found::Size(end),
            Kind::Each => Found::Nothing,
            Kind::Counted if !per => Found::Nothing,
            Kind::Percent
                if self.number(i).is_some_and(|n| self.0[i..n].iter().filter(|c| digit(**c)).count() > 2 && self.0[i..n].iter().all(|c| digit(*c))) =>
            {
                Found::Unclear // "100% pure"
            }
            Kind::Gram if !per && (topical || !self.small(i)) => Found::Size(end),
            _ => Found::Strength(end, per || first == Kind::Percent),
        }
    }
}

/// "Paracetamol 500mg caps" → ("Paracetamol caps", "500mg"). None: not sure, so somebody has to look at the box.
pub fn split(name: &str) -> Option<(String, String)> {
    let text = Text(name.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect());
    let (chars, low) = (&text.0, text.0.iter().map(|c| lower(*c)).collect::<String>());
    let words = |s: &str| -> Vec<String> { s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() };
    let has = |list: &[&str]| words(&low).iter().any(|w| list.contains(&w.as_str()));
    if has(DEVICES) {
        return None;
    }
    let topical = has(TOPICAL);
    let (mut found, mut sized) = (None, false);
    // What is left when the strength and the size of the pack are gone.
    let mut rest: String = String::new();
    let mut i = 0;
    while i < chars.len() {
        if !digit(chars[i]) {
            rest.push(lower(chars[i]));
            i += 1;
            continue;
        }
        let starts = i == 0 || matches!(chars[i - 1], ' ' | '(' | '[');
        match text.strength(i, topical) {
            Found::Unclear => return None,
            Found::Strength(end, complete) => {
                let ends = match text.at(end) {
                    None | Some(' ' | ')' | ']' | ';') => true,
                    Some(',' | '.') => !text.at(end + 1).is_some_and(char::is_alphanumeric),
                    _ => false,
                };
                if found.is_some() || !starts || !ends {
                    return None;
                }
                found = Some((i, end, complete));
                rest.push('§');
                i = end;
            }
            Found::Size(end) => {
                sized = true;
                rest.push('¤');
                i = end;
            }
            Found::Nothing => {
                while i < chars.len() && digit(chars[i]) {
                    rest.push(chars[i]);
                    i += 1;
                }
            }
        }
    }
    let (start, end, complete) = found?;
    // "Gentamicin 80mg 2ml": 80 mg in how much?
    if sized && !complete {
        return None;
    }
    let around: Vec<&str> = rest.split(' ').collect();
    for (at, word) in around.iter().enumerate() {
        let (before, after) = (at.checked_sub(1).map_or("", |b| around[b]), around.get(at + 1).copied().unwrap_or(""));
        if word.contains('§') {
            let link = |w: &str| LINKS.contains(&w) || (!w.is_empty() && !w.chars().any(char::is_alphanumeric) && !w.contains('¤'));
            let after = if after == "x" || after == "×" { "" } else { after }; // "500mg x 10" is a pack
            if link(before) || link(after) || before.ends_with(['-', '–', '+', '/', '&', ':']) || after.starts_with(['-', '–', '+', '/', '&', ':']) {
                return None;
            }
        }
        // A number that nobody explained: "Artemether 20 + Lumefantrine 120mg", "1 000 mg", "1:200000".
        let bare = word.chars().any(digit) && !word.chars().any(char::is_alphabetic) && !word.contains(['§', '¤']);
        let pack = ["x", "×"].contains(&before) || PIECES.contains(&after.trim_end_matches([',', '.', ')']));
        if bare && (!pack || after.contains('§')) {
            return None;
        }
    }
    let part = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
    let name = format!("{} {}", part(0, start), part(end, chars.len()));
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ").replace("( ", "(").replace(" )", ")").replace("[ ", "[").replace(" ]", "]");
    let name = name.replace("()", "").replace("[]", "").replace(" ,", ",").replace(" ;", ";").replace(" .", ".");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches([' ', ',', ';', '.']).to_string();
    let real = words(&name).iter().any(|w| w.chars().filter(|c| c.is_alphabetic()).count() > 2 && !PIECES.contains(&w.to_lowercase().as_str()));
    real.then(|| (name, part(start, end)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usual_names_are_split() {
        for (name, want, strength) in [
            ("Paracetamol 500mg", "Paracetamol", "500mg"),
            ("Paracetamol 500 MG", "Paracetamol", "500 MG"),
            ("  Paracetamol   500 mg  tablets ", "Paracetamol tablets", "500 mg"),
            ("500mg Paracetamol", "Paracetamol", "500mg"),
            ("Paracetamol (500mg)", "Paracetamol", "500mg"),
            ("Panadol (Paracetamol 500mg)", "Panadol (Paracetamol)", "500mg"),
            ("Panadol (500mg caps)", "Panadol (caps)", "500mg"),
            ("Paracetamol, 500mg", "Paracetamol", "500mg"),
            ("Paracetamol 500mg.", "Paracetamol", "500mg"),
            ("Paracetamol 500mg x 100", "Paracetamol x 100", "500mg"),
            ("Paracetamol 500mg 10x10", "Paracetamol 10x10", "500mg"),
            ("Paracetamol 500mg 24's", "Paracetamol 24's", "500mg"),
            ("Paracetamol 500mg 20 tablets", "Paracetamol 20 tablets", "500mg"),
            ("Paracetamol syrup 120mg/5ml 60ml", "Paracetamol syrup 60ml", "120mg/5ml"),
            ("Cetirizine 5mg/5ml", "Cetirizine", "5mg/5ml"),
            ("Cetirizine 5 mg / 5 ml", "Cetirizine", "5 mg / 5 ml"),
            ("Co-amoxiclav 250 mg/62.5 mg", "Co-amoxiclav", "250 mg/62.5 mg"),
            ("Co-amoxiclav 250mg/62.5mg/5ml", "Co-amoxiclav", "250mg/62.5mg/5ml"),
            ("Co-amoxiclav 1g/125mg", "Co-amoxiclav", "1g/125mg"),
            ("Artemether/Lumefantrine 20/120mg", "Artemether/Lumefantrine", "20/120mg"),
            ("Losartan + HCT 50mg+12.5mg", "Losartan + HCT", "50mg+12.5mg"),
            ("Budesonide 160/4.5 mcg/dose", "Budesonide", "160/4.5 mcg/dose"),
            ("Betamethasone cream 0.1%", "Betamethasone cream", "0.1%"),
            ("Betamethasone 0,1 % crème 15g", "Betamethasone crème 15g", "0,1 %"),
            ("Hydrocortisone 1% w/w ointment", "Hydrocortisone ointment", "1% w/w"),
            ("Dextrose 5% 500ml", "Dextrose 500ml", "5%"),
            ("Dextrose 5% 500 ml", "Dextrose 500 ml", "5%"),
            ("Insulin 100 IU/ml", "Insulin", "100 IU/ml"),
            ("Insulin 100 units/ml 10ml", "Insulin 10ml", "100 units/ml"),
            ("Vitamin D3 1000 IU", "Vitamin D3", "1000 IU"),
            ("Vitamin A 5000 IU caps", "Vitamin A caps", "5000 IU"),
            ("Vitamine D 0,5 mg", "Vitamine D", "0,5 mg"),
            ("Nystatin 100,000 IU/ml", "Nystatin", "100,000 IU/ml"),
            ("Vitamin B12 1000mcg", "Vitamin B12", "1000mcg"),
            ("Cefuroxime 1.5 g", "Cefuroxime", "1.5 g"),
            ("Ceftriaxone 1g inj", "Ceftriaxone inj", "1g"),
            ("Oral rehydration salts 20.5g/l", "Oral rehydration salts", "20.5g/l"),
            ("Mupirocin 20mg/g 15g", "Mupirocin 15g", "20mg/g"),
            ("Fentanyl patch 25µg/h", "Fentanyl patch", "25µg/h"),
            ("Salbutamol 100mcg 200 doses", "Salbutamol 200 doses", "100mcg"),
            ("5-FU cream 5%", "5-FU cream", "5%"),
            ("6-Mercaptopurine 50mg", "6-Mercaptopurine", "50mg"),
            ("Alcohol 70%", "Alcohol", "70%"),
            ("باراسيتامول 500 ملغ", "باراسيتامول", "500 ملغ"),
            ("باراسيتامول ٥٠٠ ملغ أقراص", "باراسيتامول أقراص", "٥٠٠ ملغ"),
            ("أموكسيسيلين 250 ملغ/5 مل", "أموكسيسيلين", "250 ملغ/5 مل"),
            ("باراسيتامول 500mg", "باراسيتامول", "500mg"),
        ] {
            assert_eq!(split(name), Some((want.into(), strength.into())), "{name}");
        }
    }

    #[test]
    fn no_suggestion_is_better_than_a_wrong_one() {
        for name in [
            "",
            "500mg",
            "Tabs 500mg",
            "Panadol Extra",
            "Vitamin B12",
            "B12",
            "B 12 1000mcg",
            "Vitamin C 1000",
            "Aspirin 75",
            "بانادول إكسترا",
            "فيتامين سي 1000",
            "فيتامين ب12",
            // How much is in the pack.
            "Cough syrup 100ml",
            "Cough syrup 1 L",
            "Hydrocortisone cream 15g",
            "Aciclovir cream 2g",
            "Tetracycline eye ointment 3.5g",
            "Baby milk 400g",
            "Baby milk 1,000 g",
            "Gloves 10 units",
            "Condoms 3",
            // Things that are not medicine.
            "Syringe 5ml",
            "Insulin syringe 100IU",
            "Cannula 18G",
            "Needle 21G",
            "Aloe vera 100% pure",
            "Sun cream SPF 50",
            // A number in groups of three: "000 mg" would be deadly nonsense.
            "Amoxicilline 1 000 mg",
            "Vitamine D 100 000 UI",
            "Vitamine D x 100 000 UI",
            // Only a part of the strength.
            "Artemether 20 + Lumefantrine 120mg",
            "Sulfamethoxazole 400mg Trimethoprim 80",
            "Artemether 20mg Lumefantrine 120mg",
            "Artemether 20mg/Lumefantrine 120mg",
            "Artemether 20mg + Lumefantrine 120mg",
            "Paracetamol 500mg + caffeine",
            "Paracetamol 500mg,caffeine 65mg",
            "Lidocaine 2% adrenaline 1:200000",
            "Co-amoxiclav 500/125",
            "Co-amoxiclav 625mg (500/125)",
            "Ibuprofen 100 mg per 5 ml",
            "Ibuprofen 100mg in 5ml",
            "Ibuprofen 100mg 5ml",
            "Ibuprofen 100mg/5",
            "Gentamicin 80mg 2ml",
            "Promethazine 5/5ml",
            "Clotrimazole 10mg 20g",
            // More than one, or a range.
            "Metformin 500mg 850mg",
            "Warfarin 1mg-5mg",
            "Warfarin 1-5mg",
            "Warfarin 1 - 5mg",
            "Prednisolone 5 or 10mg",
            "Prednisolone 5mg or 10mg",
            "Dolo 650 650mg",
            "Paracetamol 10x500mg",
            "Paracetamol 10 x 500mg",
            // Unusual ways to write.
            "Amox500mg",
            "Coq10mg",
            "Digoxin .25mg",
            "Paracetamol-500mg",
            "Paracetamol 500mg/day",
            "Paracetamol 500mg/5ml/100ml",
            "Paracetamol 500mgs/tabs",
            "Paracetamol 500 m g",
            "Paracetamol 500milligrams",
            "Penicillin 5 mega",
            "Paracetamol 500mg*",
        ] {
            assert_eq!(split(name), None, "{name}");
        }
    }

    /// Whatever somebody typed: nothing is lost, added or changed, and the strength is one piece of the old name.
    #[test]
    fn every_letter_and_digit_stays() {
        let (starts, middles, ends) = (
            ["Amoxicillin", "Vit. B12", "دواء", "A/B", "Zinc-C", "Cream of X", "(Old) Panadol", "Élixir"],
            ["500mg", "5 mg/5 ml", "0,1%", "1 000 mg", "100IU/ml", "1.5 g", "20/120 mg", "(250mg)", "[1%]", "10", "3x4", "٥٠ ملغ", "2 mg;"],
            ["", "tabs", "x 10", "100ml", "15 g", "+ caffeine", "10mg", "BP 2020", "(new)", "24's", ", caps", "/ 5"],
        );
        let kept = |s: &str| {
            let mut all: Vec<char> = s.chars().filter(|c| c.is_alphanumeric() || *c == '%').collect();
            all.sort_unstable();
            all
        };
        let mut split_up = 0;
        let names = |a: &str| middles.map(|b| ends.map(|c| format!("{a} {b} {c}"))).concat();
        for name in starts.map(names).concat() {
            if let Some((rest, strength)) = split(&name) {
                assert_eq!(kept(&name), kept(&format!("{rest} {strength}")), "{name}");
                assert!(name.contains(&strength), "{name}: {strength}");
                assert!(strength.starts_with(digit) && !strength.ends_with(digit), "{name}: {strength}");
                split_up += 1;
            }
        }
        assert!(split_up > 100, "{split_up}");
    }
}
