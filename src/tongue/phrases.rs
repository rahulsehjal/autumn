//! What Autumn says by herself, and short orders, in the other languages.
//!
//! `english.txt` lists all that she can say, and the orders that need no AI. Each
//! language has a file of the same form:
//!
//! ```text
//! [says]
//! I'm listening. => मैं सुन {रहा|रही} हूँ।
//! [orders]
//! open {} => {} खोलो | {} खोल दो
//! ```
use super::{Sound, Tongue};
use crate::{pc, sites};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

/// This English text in another language, or the same if it is not known. `man`
/// is true if the one who speaks is a man. Several sentences are only translated
/// if all of them are known, because half of each language is worse than English.
pub fn to(t: Tongue, text: &str, man: bool) -> String {
    table(t).map_or_else(|| text.to_string(), |t| t.say(text, man))
}

/// The English order that this is, if it is a known one. The name at the
/// beginning or at the end becomes "Autumn, ", and the name alone "Autumn".
pub fn from(t: Tongue, text: &str) -> Option<String> {
    table(t)?.order(text)
}

/// "Non, ne l'envoie pas", "ये मत भेजो": a refusal in words that are no order. None
/// if they say nothing about it, and false for "No hay problema", which only
/// begins like one.
pub fn refuses(t: Tongue, text: &str) -> Option<bool> {
    table(t)?.refusal(text)
}

/// Nothing that Autumn says by herself is longer than this.
const LONG: usize = 4000;
/// An order has not more words than this. Some have a text to be typed.
const WORDS: usize = 60;

fn table(t: Tongue) -> Option<&'static Table> {
    static HINDI: LazyLock<Table> = LazyLock::new(|| Table::new(Tongue::Hindi, include_str!("hi.txt")));
    static PUNJABI: LazyLock<Table> = LazyLock::new(|| Table::new(Tongue::Punjabi, include_str!("pa.txt")));
    static SPANISH: LazyLock<Table> = LazyLock::new(|| Table::new(Tongue::Spanish, include_str!("es.txt")));
    static FRENCH: LazyLock<Table> = LazyLock::new(|| Table::new(Tongue::French, include_str!("fr.txt")));
    match t {
        Tongue::English => None,
        Tongue::Hindi => Some(&HINDI),
        Tongue::Punjabi => Some(&PUNJABI),
        Tongue::Spanish => Some(&SPANISH),
        Tongue::French => Some(&FRENCH),
    }
}

// ---- The files ----

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Section {
    Says,
    Orders,
    Names,
    Numbers,
    Fillers,
}

struct Line<'a> {
    section: Section,
    /// The English side, and what stands behind the arrow, if anything.
    left: &'a str,
    right: &'a str,
}

/// The lines of a file, and those that are none.
fn read(text: &str) -> (Vec<Line<'_>>, Vec<&str>) {
    let (mut lines, mut broken, mut now) = (Vec::new(), Vec::new(), None);
    for line in text.trim_start_matches('\u{FEFF}').lines().map(str::trim).filter(|l| !l.is_empty()) {
        let section = match line.trim_start_matches(['#', ' ']) {
            "[says]" => Some(Section::Says),
            "[orders]" => Some(Section::Orders),
            "[names]" => Some(Section::Names),
            "[numbers]" => Some(Section::Numbers),
            "[fillers]" => Some(Section::Fillers),
            _ => None,
        };
        if section.is_some() {
            now = section;
        } else if !line.starts_with('#') {
            match (now, line.split_once("=>")) {
                (Some(section), Some((left, right))) if !left.trim().is_empty() => lines.push(Line { section, left: left.trim(), right: right.trim() }),
                _ => broken.push(line),
            }
        }
    }
    (lines, broken)
}

/// All ways to say an order or a name.
fn ways(right: &str) -> impl Iterator<Item = &str> {
    right.split('|').map(str::trim).filter(|w| !w.is_empty())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Kind {
    /// `{}`: in a text, a part that is translated by itself. In an order, a name.
    Part,
    /// `{*}`: any words, which stay as they are.
    Words,
    /// `{n}`: a number.
    Number,
}

/// A place for something else. There can be several of a kind: `{1}`, `{*2}`.
type Slot = (Kind, u8);

#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Text(String),
    Slot(Slot),
}

/// Cut a line at its brackets. `{he|she}` is the word for a man or for a woman.
/// None if that makes no sense.
fn pieces(text: &str, man: bool) -> Option<Vec<Piece>> {
    let (mut all, mut rest, mut fixed) = (Vec::new(), text, String::new());
    while let Some((before, after)) = rest.split_once('{') {
        let (inner, more) = after.split_once('}')?;
        fixed += before;
        rest = more;
        if let Some((his, her)) = inner.split_once('|') {
            fixed += if man { his } else { her };
            continue;
        }
        let (kind, number) = match inner.chars().next() {
            Some('*') => (Kind::Words, &inner[1..]),
            Some('n') => (Kind::Number, &inner[1..]),
            _ => (Kind::Part, inner),
        };
        // `{}` is the next one of its kind, counted from the left.
        let before = all.iter().filter(|p| matches!(p, Piece::Slot((k, _)) if *k == kind)).count();
        let number = if number.is_empty() { before as u8 + 1 } else { number.parse().ok()? };
        if !fixed.is_empty() {
            all.push(Piece::Text(std::mem::take(&mut fixed)));
        }
        all.push(Piece::Slot((kind, number)));
    }
    if rest.contains('}') {
        return None;
    }
    fixed += rest;
    if !fixed.is_empty() {
        all.push(Piece::Text(fixed));
    }
    Some(all)
}

/// Everything that is known about one language.
struct Table {
    tongue: Tongue,
    /// What Autumn says, for a woman and for a man.
    says: HashMap<String, [String; 2]>,
    /// The same with places for something else, those with most text first.
    patterns: Vec<Pattern>,
    /// Which of them begin with this word, and which with something else.
    begin: HashMap<String, Vec<usize>>,
    loose: Vec<usize>,
    /// Short orders, by their words.
    orders: HashMap<String, String>,
    shapes: Vec<Shape>,
    /// Which shapes begin with this word, or end with it if they begin with
    /// something else.
    ends: HashMap<String, Vec<usize>>,
    /// Names by their words, and the English ones in small letters by themselves.
    names: HashMap<String, String>,
    written: HashMap<String, String>,
    /// What Autumn and Jarvis are called.
    people: HashSet<String>,
    /// The same for Henry, who may also be a friend of theirs.
    his: HashSet<String>,
    numbers: HashMap<String, u32>,
    counted: HashMap<u32, String>,
    fillers: HashSet<String>,
    /// The fillers that are no part of a text to be typed.
    polite: HashSet<String>,
    /// The lists of `Care`, with words as they are compared.
    and: HashSet<String>,
    verbs: HashSet<String>,
    not: HashSet<String>,
    works: HashSet<String>,
    lost: HashSet<String>,
    beside: HashSet<String>,
    moment: HashSet<String>,
    before: HashSet<String>,
    refuse: HashSet<String>,
    fine: HashSet<String>,
    at: HashSet<String>,
    files: HashSet<String>,
    press: [HashSet<String>; 2],
    nowhere: HashSet<String>,
    /// How many words the longest name or number has.
    longest: usize,
    /// What was asked for already, because the capsule is painted again and again.
    told: [Mutex<HashMap<String, String>>; 2],
}

struct Pattern {
    left: Vec<Piece>,
    /// For a woman and for a man.
    right: [Vec<Piece>; 2],
    /// How many letters are not open.
    fixed: usize,
    /// "{} and {}" is only a part of something: many sentences look like this.
    part: bool,
}

/// An order with a name, a number or some words in it.
struct Shape {
    /// The words are written down as they are.
    typed: bool,
    words: Vec<Want>,
    english: Vec<Piece>,
    fixed: usize,
}

#[derive(Debug, PartialEq)]
enum Want {
    Word(String),
    Slot(Slot),
}

/// What a line with a number or a name in it becomes if that does not go with the
/// words around it: how it begins and ends, and how it is right.
type Odd = (Tongue, [&'static str; 2], [&'static str; 2]);
const ODD: &[Odd] = &[
    (Tongue::Spanish, ["las una ", ""], ["la una ", ""]),
    (Tongue::Spanish, ["las doce y ", " de la mañana"], ["las doce y ", " de la noche"]),
    (Tongue::Spanish, ["temporizador de una minutos", ""], ["temporizador de un minuto", ""]),
    (Tongue::Spanish, ["temporizador de una segundos", ""], ["temporizador de un segundo", ""]),
    (Tongue::Spanish, ["temporizador de una horas", ""], ["temporizador de una hora", ""]),
    (Tongue::Spanish, ["temporizador de veintiuno ", "s"], ["temporizador de veintiún ", "s"]),
    (Tongue::Spanish, ["temporizador de ", " y uno minutos"], ["temporizador de ", " y un minutos"]),
    (Tongue::Spanish, ["temporizador de ", " y uno segundos"], ["temporizador de ", " y un segundos"]),
    (Tongue::French, ["une heures ", ""], ["une heure ", ""]),
    (Tongue::French, ["douze heures ", " du matin"], ["minuit ", ""]),
    (Tongue::French, ["douze heures ", " de l'après-midi"], ["midi ", ""]),
    (Tongue::French, ["minuteur de une ", "s"], ["minuteur d'une ", ""]),
    (Tongue::Hindi, ["सुबह के बारह ", ""], ["रात के बारह ", ""]),
    (Tongue::Punjabi, ["ਸਵੇਰ ਦੇ ਬਾਰਾਂ ", ""], ["ਰਾਤ ਦੇ ਬਾਰਾਂ ", ""]),
    (Tongue::Punjabi, ["", "ਟੈਬ ਖੋਲ੍ਹ ਦਿੱਤਾ।"], ["", "ਟੈਬ ਖੋਲ੍ਹ ਦਿੱਤੀ।"]),
    (Tongue::Punjabi, ["", "ਵਿੰਡੋ ਖੋਲ੍ਹ ਦਿੱਤਾ।"], ["", "ਵਿੰਡੋ ਖੋਲ੍ਹ ਦਿੱਤੀ।"]),
    (Tongue::Punjabi, ["", "ਨਤੀਜੇ ਖੋਲ੍ਹ ਦਿੱਤਾ।"], ["", "ਨਤੀਜੇ ਖੋਲ੍ਹ ਦਿੱਤੇ।"]),
    (Tongue::Punjabi, ["", "ਨਤੀਜੇ ਨਵੀਂ ਟੈਬ ਵਿੱਚ ਖੋਲ੍ਹ ਦਿੱਤਾ।"], ["", "ਨਤੀਜੇ ਨਵੀਂ ਟੈਬ ਵਿੱਚ ਖੋਲ੍ਹ ਦਿੱਤੇ।"]),
    (Tongue::Punjabi, ["", "ਸੈਟਿੰਗਾਂ ਖੋਲ੍ਹ ਦਿੱਤਾ।"], ["", "ਸੈਟਿੰਗਾਂ ਖੋਲ੍ਹ ਦਿੱਤੀਆਂ।"]),
    (Tongue::Punjabi, ["", "ਤਸਵੀਰਾਂ ਖੋਲ੍ਹ ਦਿੱਤਾ।"], ["", "ਤਸਵੀਰਾਂ ਖੋਲ੍ਹ ਦਿੱਤੀਆਂ।"]),
    (Tongue::Punjabi, ["", "ਸੈਟਿੰਗਾਂ ਖੁੱਲ੍ਹਾ ਹੈ।"], ["", "ਸੈਟਿੰਗਾਂ ਖੁੱਲ੍ਹੀਆਂ ਹਨ।"]),
    (Tongue::Punjabi, ["", "ਸੈਟਿੰਗਾਂ ਖੁੱਲ੍ਹਾ ਨਹੀਂ ਹੈ"], ["", "ਸੈਟਿੰਗਾਂ ਖੁੱਲ੍ਹੀਆਂ ਨਹੀਂ ਹਨ"]),
];

/// Words that show that an order with any words in it is not as simple as it
/// looks. Then the AI has to read it. Each is a list with spaces.
struct Care {
    /// "And" and "then". With one of these verbs beside it, there is a second order.
    and: &'static str,
    verbs: &'static str,
    /// "Don't", where it stands beside the verb.
    not: &'static str,
    /// A poem is to be made up, and a password is never typed.
    works: &'static str,
    /// An order never begins with one of these. The beginning has been lost.
    lost: &'static str,
    /// What changes nothing beside a "stop", a "wait" or a "no". This and the next
    /// four are ways with a | between them.
    beside: &'static str,
    /// The same, but not beside a "no": "non, maintenant" means now.
    moment: &'static str,
    /// What can stand before a refusal.
    before: &'static str,
    /// How a refusal begins that is no order: "ne l'envoie pas".
    refuse: &'static str,
    /// What begins like a refusal, but is none.
    fine: &'static str,
    /// "On" and "in", beside the name of a place.
    at: &'static str,
    /// Who looks for a file does not want it to be looked up on the web.
    files: &'static str,
    /// Enter, and to press it. Both together are never a text to be typed.
    press: [&'static str; 2],
    /// Not the way to a place: "cómo llegar a ser médico".
    nowhere: &'static str,
}

const CARE: [(Tongue, Care); 4] = [
    (Tongue::Hindi, Care {
        and: "और फिर तो",
        verbs: "करो करके खोलो खोलकर बताओ दिखाओ सुनाओ पढ़ो भेजो भेजकर लिखो बनाओ चलाओ जाओ दो देना करना बताना दिखाना भेजना लाओ लो निकालो दबाओ दबा दबाना दबाइए मारो सेव हटाओ कीजिए दीजिए",
        not: "मत नहीं ना न",
        works: "कविता चिट्ठी पत्र ईमेल मेल निबंध कहानी लिस्ट सूची सारांश मैसेज संदेश रिपोर्ट लेख भाषण कोड पासवर्ड",
        lost: "को का के से में पर",
        beside: "यार | भाई | जी | ना | अच्छा | लेकिन | मगर | पर | मैंने कहा | मैंने कहा ना | मैंने बोला",
        moment: "अब | अभी | तुरंत | जल्दी | बस | ठीक है | वहीं | यहीं",
        before: "लेकिन | मगर | पर | हाँ | जी | रुको | एक मिनट | ठीक है | अच्छा | यार | भाई | सुनो | नहीं तो",
        refuse: "नहीं | नही | मत | ना | न",
        fine: "कोई बात नहीं | कोई दिक्कत नहीं | कोई परेशानी नहीं | कोई समस्या नहीं | कोई प्रॉब्लम नहीं | पता नहीं | नहीं पता | मुझे नहीं पता | मुझे पता नहीं | नहीं मालूम | मालूम नहीं | मुझे नहीं मालूम | चिंता मत करो | फ़िक्र मत करो | टेंशन मत लो | देर मत करो | मत रुको | रुको मत | रुकना मत",
        at: "पर पे में",
        files: "फ़ाइल फाइलें फाइलों फ़ोल्डर फोल्डरों",
        press: ["एंटर इंटर एन्टर enter", "दबाओ दबा दबाना दबाइए मारो press"],
        nowhere: "",
    }),
    (Tongue::Punjabi, Care {
        and: "ਅਤੇ ਤੇ ਫਿਰ ਫੇਰ",
        verbs: "ਕਰੋ ਕਰਕੇ ਖੋਲ੍ਹੋ ਖੋਲੋ ਦੱਸੋ ਦਿਖਾਓ ਸੁਣਾਓ ਪੜ੍ਹੋ ਭੇਜੋ ਲਿਖੋ ਬਣਾਓ ਚਲਾਓ ਜਾਓ ਦਿਓ ਦੇਣਾ ਕਰਨਾ ਲਿਆਓ ਲਓ ਕੱਢੋ ਦਬਾਓ ਦਬਾ ਦੱਬੋ ਮਾਰੋ ਸੇਵ ਹਟਾਓ ਦੇ",
        not: "ਨਾ ਨਹੀਂ ਨਾਂ ਮਤ",
        works: "ਕਵਿਤਾ ਚਿੱਠੀ ਪੱਤਰ ਈਮੇਲ ਮੇਲ ਨਿਬੰਧ ਕਹਾਣੀ ਲਿਸਟ ਸੂਚੀ ਮੈਸੇਜ ਸੁਨੇਹਾ ਰਿਪੋਰਟ ਲੇਖ ਭਾਸ਼ਣ ਕੋਡ ਪਾਸਵਰਡ",
        lost: "ਨੂੰ ਦਾ ਦੇ ਤੋਂ ਵਿੱਚ",
        beside: "ਯਾਰ | ਭਾਈ | ਵੀਰ | ਜੀ | ਨਾ | ਅੱਛਾ | ਪਰ | ਲੇਕਿਨ | ਮੈਂ ਕਿਹਾ | ਮੈਂ ਕਿਹਾ ਨਾ",
        moment: "ਹੁਣ | ਹੁਣੇ | ਛੇਤੀ | ਜਲਦੀ | ਬੱਸ | ਠੀਕ ਹੈ | ਉੱਥੇ ਹੀ | ਇੱਥੇ ਹੀ",
        before: "ਪਰ | ਲੇਕਿਨ | ਹਾਂ | ਜੀ | ਰੁਕੋ | ਇੱਕ ਮਿੰਟ | ਠੀਕ ਹੈ | ਯਾਰ | ਭਾਈ | ਵੀਰ",
        refuse: "ਨਹੀਂ | ਨਾ | ਨਾਂਹ | ਮਤ",
        fine: "ਕੋਈ ਗੱਲ ਨਹੀਂ | ਕੋਈ ਦਿੱਕਤ ਨਹੀਂ | ਕੋਈ ਸਮੱਸਿਆ ਨਹੀਂ | ਕੋਈ ਪ੍ਰੌਬਲਮ ਨਹੀਂ | ਪਤਾ ਨਹੀਂ | ਨਹੀਂ ਪਤਾ | ਮੈਨੂੰ ਨਹੀਂ ਪਤਾ | ਮੈਨੂੰ ਪਤਾ ਨਹੀਂ | ਚਿੰਤਾ ਨਾ ਕਰੋ | ਫ਼ਿਕਰ ਨਾ ਕਰੋ | ਟੈਂਸ਼ਨ ਨਾ ਲਓ | ਦੇਰ ਨਾ ਕਰੋ | ਨਾ ਰੁਕੋ",
        at: "ਤੇ ਉੱਤੇ ਵਿੱਚ 'ਚ",
        files: "ਫਾਈਲ ਫਾਈਲਾਂ ਫਾਇਲ ਫਾਇਲਾਂ ਫੋਲਡਰ ਫੋਲਡਰਾਂ",
        press: ["ਐਂਟਰ ਇੰਟਰ enter", "ਦਬਾਓ ਦਬਾ ਦੱਬੋ ਮਾਰੋ press"],
        // Most words that end with "ਨ" are names, such as "ਸਟੇਸ਼ਨ".
        nowhere: "ਕਰਨ ਪੜ੍ਹਨ ਭਰਨ ਮਾਰਨ ਸੁਣਨ ਬਣਨ ਜਾਣਨ ਉਤਰਨ ਲੜਨ",
    }),
    (Tongue::Spanish, Care {
        and: "y e luego después",
        verbs: "manda mándame mándalo mándala mándaselo envía envíame envíalo envíaselo dime cuéntame lee léeme léelo abre ábrelo ábrela ábreme muestra muéstrame dame haz hazme escribe escríbelo escríbeme resume resúmeme \
            compara cópialo copia guarda guárdalo pon ponlo ponla ponme reproduce descarga descárgalo compra cómpralo elige explica explícame traduce tradúcelo cierra busca ve entra presiona presiónalo pulsa oprime dale clic borra bórralo pega pégalo imprime imprímelo teclea selecciona selecciónalo publícalo reserva resérvalo",
        not: "",
        works: "poema carta correo email mail ensayo cuento historia lista resumen mensaje informe artículo discurso código contraseña palabra frase párrafo",
        lost: "",
        beside: "pero | ay | oh | ah | hombre | tío | amigo | he dicho | te he dicho | dije | te dije | te digo",
        moment: "ya | ahí | aquí | eso | inmediatamente | enseguida | mejor",
        before: "pero | de acuerdo | está bien | ay | oh | ah | sí | espera | un momento | para | perdón | mira | por ahora",
        refuse: "no | nunca | jamás | tampoco | ni | eso no | ese no | esa no | esto no | este no | esta no | así no | ahí no | prefiero que no | prefiero no",
        fine: "no hay problema | no hay de qué | no pasa nada | no te preocupes | no se preocupe | no lo dudes | no lo sé | no tengo idea",
        at: "en",
        files: "archivo archivos carpeta carpetas fichero ficheros",
        press: ["enter intro", "presiona pulsa oprime dale aprieta press"],
        nowhere: "ser tener hacer estar saber poder conocer hablar entender vivir ganar tiempo fin final principio línea página pestaña configuración conclusión acuerdo",
    }),
    (Tongue::French, Care {
        and: "et puis ensuite",
        verbs: "envoie envoyez dis dites lis lisez ouvre ouvrez montre montrez donne donnez fais faites écris écrivez résume résumez compare comparez copie copiez enregistre mets mettez télécharge achète choisis \
            explique expliquez traduis traduisez raconte ferme cherche va joue lance appuie appuyez passe réserve réservez valide validez clique cliquez tape colle collez efface effacez supprime sauvegarde sauvegardez sélectionne imprime imprimez publie",
        not: "pas plus jamais rien",
        works: "poème lettre mail email courriel essai histoire conte liste résumé message rapport article discours code mot paragraphe",
        lost: "",
        beside: "mais | oh | ah | bon | allez | alors | enfin | j'ai dit | je t'ai dit | je t'ai dit de | je t'ai dit d'",
        moment: "maintenant | tout de suite | immédiatement | là | c'est bon | ça suffit",
        before: "mais | d'accord | c'est bon | oh | ah | bon | alors | oui | attends | attendez | stop | arrête | un instant | un moment | surtout | désolé | pardon | en fait | finalement",
        refuse: "non | nan | ne | n' | pas | jamais | hors de question | je ne veux pas | je veux pas | je préfère pas | je préfère que non | je n'ai pas dit | j'ai dit non | j'ai dit pas | ce n'est pas | c'est pas ça | ça non | celui-là non",
        fine: "pas mal | pas de problème | pas de problèmes | pas de souci | pas de soucis | pas grave | n'est-ce pas | n'hésite pas | n'hésitez pas | ne t'inquiète pas | ne vous inquiétez pas | t'inquiète pas | n'importe",
        at: "sur dans",
        files: "fichier fichiers dossier dossiers",
        press: ["entrée enter", "appuie appuyez valide tape clique press"],
        nowhere: "ligne page fin début onglet paragraphe diapo diapositive essentiel conclusion pied vélo",
    }),
];

const PEOPLE: &[&str] = &["autumn", "jarvis", "henry"];

/// What is said before her name, and means nothing else then.
static GREETINGS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    ["hello", "hola", "buenas", "buenos días", "buenas tardes", "buenas noches", "qué tal", "bonjour", "bonsoir", "salut", "coucou", "allô", "नमस्ते", "नमस्कार", "हेलो", "हैलो", "हाय", "ਸਤਿ ਸ੍ਰੀ ਅਕਾਲ", "ਸਤ ਸ੍ਰੀ ਅਕਾਲ", "ਸਤਿ ਸ਼੍ਰੀ ਅਕਾਲ", "ਸਤ ਸ਼੍ਰੀ ਅਕਾਲ", "ਸੱਚਿ ਸ੍ਰੀ ਅਕਾਲ", "ਹੈਲੋ", "ਹੇਲੋ", "ਨਮਸਤੇ"].iter().map(|w| plain(w)).collect()
});

impl Table {
    fn new(tongue: Tongue, text: &str) -> Self {
        let mut t = Self {
            tongue, says: HashMap::new(), patterns: Vec::new(), begin: HashMap::new(), loose: Vec::new(), orders: HashMap::new(), shapes: Vec::new(), ends: HashMap::new(), names: HashMap::new(),
            written: HashMap::new(), people: PEOPLE[..2].iter().map(|p| p.to_string()).collect(), his: HashSet::from([PEOPLE[2].to_string()]), numbers: HashMap::new(), counted: HashMap::new(), fillers: HashSet::new(), polite: HashSet::new(), and: HashSet::new(), verbs: HashSet::new(),
            not: HashSet::new(), works: HashSet::new(), lost: HashSet::new(), beside: HashSet::new(), moment: HashSet::new(), before: HashSet::new(), refuse: HashSet::new(), fine: HashSet::new(), at: HashSet::new(), files: HashSet::new(), press: Default::default(),
            nowhere: HashSet::new(), longest: 0, told: Default::default(),
        };
        for line in read(text).0.iter().filter(|l| !l.right.is_empty()) {
            match line.section {
                Section::Says => t.add_text(line.left, line.right),
                Section::Orders => ways(line.right).for_each(|w| t.add_order(line.left, w)),
                Section::Names => t.add_name(line.left, line.right),
                Section::Numbers => {
                    let Ok(n) = line.left.parse() else { continue };
                    for w in ways(line.right) {
                        t.counted.entry(n).or_insert_with(|| w.to_string());
                        t.numbers.entry(plain(w)).or_insert(n);
                    }
                }
                Section::Fillers => {
                    let all: Vec<String> = ways(line.right).chain([line.left]).map(plain).filter(|w| !w.is_empty()).collect();
                    if line.left == "please" {
                        t.polite.extend(all.iter().cloned());
                    }
                    t.fillers.extend(all);
                }
            }
        }
        if let Some((_, care)) = CARE.iter().find(|c| c.0 == tongue) {
            let set = |list: &str| list.split_whitespace().map(plain).collect::<HashSet<_>>();
            (t.and, t.verbs, t.not, t.works, t.lost) = (set(care.and), set(care.verbs), set(care.not), set(care.works), set(care.lost));
            let list = |list: &str| ways(list).map(plain).collect::<HashSet<_>>();
            (t.beside, t.moment, t.before, t.refuse, t.fine) = (list(care.beside), list(care.moment), list(care.before), list(care.refuse), list(care.fine));
            (t.at, t.files, t.press, t.nowhere) = (set(care.at), set(care.files), care.press.map(set), set(care.nowhere));
        }
        // An article can stand before it.
        t.longest = 1 + t.names.keys().chain(t.numbers.keys()).map(|n| n.split(' ').count()).max().unwrap_or(0);
        t.patterns.sort_by_key(|p| std::cmp::Reverse(p.fixed));
        for (i, p) in t.patterns.iter().enumerate() {
            match p.left.first() {
                // "Autumn (" begins with a word that ends for certain.
                Some(Piece::Text(s)) if s.contains(' ') => t.begin.entry(first_word(s).to_string()).or_default().push(i),
                _ => t.loose.push(i),
            }
        }
        for (i, s) in t.shapes.iter().enumerate() {
            let word = |w: Option<&Want>| if let Some(Want::Word(w)) = w { Some(w.clone()) } else { None };
            t.ends.entry(word(s.words.first()).or_else(|| word(s.words.last())).unwrap_or_default()).or_default().push(i);
        }
        t
    }

    fn add_text(&mut self, left: &str, right: &str) {
        let (Some(from), Some(hers), Some(his)) = (pieces(&even(left), true), pieces(right, false), pieces(right, true)) else { return };
        if let [Piece::Text(text)] = &from[..] {
            let whole = |p: Vec<Piece>| p.into_iter().map(|p| if let Piece::Text(t) = p { t } else { String::new() }).collect::<String>();
            self.says.entry(text.clone()).or_insert([whole(hers), whole(his)]);
            return;
        }
        let fixed: String = from.iter().filter_map(|p| if let Piece::Text(t) = p { Some(t.as_str()) } else { None }).collect::<Vec<_>>().join(" ");
        let open = matches!(from.first(), Some(Piece::Slot((k, _))) if *k != Kind::Number);
        let part = open && !left.ends_with(['.', '!', '?', '\u{2026}', ')']);
        self.patterns.push(Pattern { fixed: fixed.chars().filter(|c| !c.is_whitespace()).count(), left: from, right: [hers, his], part });
    }

    fn add_order(&mut self, left: &str, way: &str) {
        let (Some(english), Some(way)) = (pieces(left, true), pieces(way, true)) else { return };
        let mut words = Vec::new();
        for p in way {
            match p {
                Piece::Text(t) => words.extend(tokens(&t).into_iter().map(|t| Want::Word(t.word))),
                Piece::Slot(s) => words.push(Want::Slot(s)),
            }
        }
        if words.is_empty() {
            return;
        }
        if words.iter().all(|w| matches!(w, Want::Word(_))) {
            let all = words.iter().map(|w| if let Want::Word(w) = w { w.as_str() } else { "" }).collect::<Vec<_>>().join(" ");
            self.orders.entry(all).or_insert_with(|| left.to_string());
        } else {
            let fixed = words.iter().filter(|w| matches!(w, Want::Word(_))).count();
            self.shapes.push(Shape { typed: ["type ", "write "].iter().any(|t| left.starts_with(t)), words, english, fixed });
        }
    }

    fn add_name(&mut self, left: &str, right: &str) {
        let person = PEOPLE.contains(&left.to_lowercase().as_str());
        for w in ways(right) {
            self.written.entry(left.to_lowercase()).or_insert_with(|| w.to_string());
            if left == "Henry" {
                self.his.insert(plain(w));
            } else if person {
                self.people.insert(plain(w));
            } else {
                self.names.entry(plain(w)).or_insert_with(|| left.to_string());
            }
        }
        // Many write the name of an app as it is on the screen.
        if !person {
            self.names.entry(plain(left)).or_insert_with(|| left.to_string());
        }
    }

    // ---- What she says ----

    fn say(&self, text: &str, man: bool) -> String {
        let core = text.trim();
        if core.is_empty() || core.len() > LONG || core.contains([OPEN, SHUT]) {
            return text.to_string();
        }
        let memory = || self.told[usize::from(man)].lock().unwrap_or_else(|e| e.into_inner());
        if let Some(known) = memory().get(text) {
            return known.clone();
        }
        let done = self.translate(core, man).map_or_else(|| text.to_string(), |t| self.polished(&t));
        let mut told = memory();
        if told.len() > 500 {
            told.clear();
        }
        told.insert(text.to_string(), done.clone());
        done
    }

    /// With the right small words, but only between the words of others.
    fn polished(&self, text: &str) -> String {
        let (mut frame, mut theirs) = (String::new(), Vec::new());
        for part in text.split(OPEN) {
            match part.split_once(SHUT) {
                Some((words, more)) => {
                    theirs.push(words);
                    frame.push(OPEN);
                    frame += more;
                }
                None => frame += part,
            }
        }
        let mut theirs = theirs.into_iter();
        let mut out = String::new();
        for c in super::polish::polish(self.tongue, frame).chars() {
            if c == OPEN { out += theirs.next().unwrap_or_default() } else { out.push(c) }
        }
        out
    }

    /// What the user wants to be reminded of, or wants her to know, can be several
    /// sentences.
    fn told(&self, text: &str, man: bool) -> Option<String> {
        const HEADS: [&str; 4] = ["A reminder: ", "Reminder ", "Noted: ", "Forgotten: "];
        let head = HEADS.iter().find(|h| text.starts_with(**h))?;
        let begin = text.find(": ")? + 2;
        let rest = &text[begin..];
        // Another one can follow, or when this one was due.
        let after = |h: &str| rest.match_indices(h).map(|(at, _)| at).find(|at| rest[..*at].ends_with(['.', '!', '?', '\u{2026}', '\u{964}']));
        let end = HEADS.iter().copied().chain(["It was due "]).filter_map(|h| after(&format!(" {h}"))).min().unwrap_or(rest.len());
        let dot = if head.contains("eminder") { "." } else { "" };
        let mut words = rest[..end].trim();
        while !dot.is_empty() && let Some(less) = words.strip_suffix(['.', '\u{964}']) {
            words = less.trim_end();
        }
        if words.is_empty() {
            return None;
        }
        let frame = self.line(&format!("{}x{dot}", &text[..begin]), man, 0)?;
        let (before, close) = frame.split_once(&format!("{OPEN}x{SHUT}"))?;
        let close = if words.ends_with(['!', '?', '\u{2026}']) { close.trim_start_matches(['.', '\u{964}']) } else { close };
        let more = match rest[end..].trim() {
            "" => String::new(),
            more => format!(" {}", self.translate(more, man)?),
        };
        Some(format!("{before}{}{close}{more}", kept(words)))
    }

    fn translate(&self, text: &str, man: bool) -> Option<String> {
        let text = &*even(text);
        if let Some(whole) = self.line(text, man, 0).or_else(|| self.told(text, man)) {
            return Some(whole);
        }
        let all = sentences(text);
        if all.len() < 2 || all.len() > 40 {
            return None;
        }
        // Where the rest is known from: how it continues, and up to where.
        let mut rest: Vec<Option<(String, usize)>> = vec![None; all.len()];
        for i in (0..all.len()).rev() {
            // Some sentences are only known together.
            rest[i] = (i + 1..=all.len().min(i + 6)).rev().filter(|&k| k == all.len() || rest[k].is_some()).find_map(|k| {
                let part = &text[all[i].0..all[k - 1].1];
                let own = || (k == i + 1 && self.is_own(part)).then(|| kept(part));
                Some((self.line(part, man, 0).or_else(own)?, k))
            });
        }
        // All of it is in this language.
        if all.iter().all(|s| self.is_own(&text[s.0..s.1])) {
            return None;
        }
        let (mut out, mut i) = (String::new(), 0);
        while i < all.len() {
            let (part, next) = rest[i].as_ref()?;
            out += part;
            if *next < all.len() {
                out += &text[all[next - 1].1..all[*next].0];
            }
            i = *next;
        }
        Some(out)
    }

    /// The AI writes in this language already, and Autumn adds a sentence.
    fn is_own(&self, text: &str) -> bool {
        const SPANISH: &[&str] = &["el", "la", "los", "las", "de", "que", "en", "un", "una", "es", "est\u{E1}", "se", "por", "para", "con", "del", "al", "lo", "ya"];
        const FRENCH: &[&str] = &["le", "la", "les", "de", "des", "du", "que", "un", "une", "est", "et", "en", "il", "ce", "vous", "je", "dans", "pour", "c'est", "sur"];
        let has = |from: char, to: char| text.chars().any(|c| (from..=to).contains(&c));
        let few = match self.tongue {
            Tongue::English => return true,
            Tongue::Hindi => return has('\u{900}', '\u{97F}'),
            Tongue::Punjabi => return has('\u{A00}', '\u{A7F}'),
            Tongue::Spanish => SPANISH,
            Tongue::French => FRENCH,
        };
        !super::is_english(text) && text.to_lowercase().split(|c: char| !c.is_alphanumeric() && c != '\'').any(|w| few.contains(&w))
    }

    /// One line of the list. `deep` is above zero for a part of another one.
    fn line(&self, text: &str, man: bool, deep: usize) -> Option<String> {
        let who = usize::from(man);
        if let Some(t) = self.says.get(text) {
            return Some(t[who].clone());
        }
        let (mut a, mut b) = (self.begin.get(first_word(text)).into_iter().flatten().peekable(), self.loose.iter().peekable());
        // Both lists have the one with most text first.
        while let Some(i) = match (a.peek(), b.peek()) {
            (Some(x), Some(y)) if x < y => a.next(),
            (Some(_), None) => a.next(),
            _ => b.next(),
        } {
            let p = &self.patterns[*i];
            let Some(caught) = fit(&p.left, text).filter(|_| deep > 0 || !p.part) else { continue };
            let mut out = String::new();
            for piece in &p.right[who] {
                match piece {
                    Piece::Text(t) => out += t,
                    Piece::Slot(s) => {
                        let found = caught.iter().find(|c| c.0 == *s).map_or("", |c| c.1);
                        out += &match s.0 {
                            Kind::Part => self.part(found, man, deep + 1),
                            Kind::Number => self.number(found),
                            Kind::Words => kept(found),
                        };
                    }
                }
            }
            return Some(self.smooth(out, &p.left));
        }
        None
    }

    /// "One minutes" is one minute.
    fn smooth(&self, out: String, left: &[Piece]) -> String {
        if self.tongue == Tongue::French && left.iter().any(|p| matches!(p, Piece::Text(t) if t.starts_with("st of "))) {
            return out.replacen(" 1 ", " 1er ", 1);
        }
        let right = |(t, from, to): &Odd| Some(format!("{}{}{}", to[0], out.strip_prefix(from[0]).filter(|_| *t == self.tongue)?.strip_suffix(from[1])?, to[1]));
        ODD.iter().find_map(right).unwrap_or(out)
    }

    /// What was caught: "5 minutes", "Calculator" or "Paint and YouTube". What is
    /// not known is a name, and stays.
    fn part(&self, text: &str, man: bool, deep: usize) -> String {
        if let Some(t) = self.says.get(text) {
            return t[usize::from(man)].clone();
        }
        if let Some(name) = self.written.get(&text.to_lowercase()) {
            return name.clone();
        }
        if deep < 5 && let Some(t) = self.line(text, man, deep) {
            return t;
        }
        if deep < 5 && text.contains(", ") && !text.contains('"') {
            return text.split(", ").map(|t| self.part(t, man, 5)).collect::<Vec<_>>().join(", ");
        }
        self.number(text)
    }

    /// "ten" in this language. Digits are the same everywhere.
    fn number(&self, text: &str) -> String {
        let spelled = |t: &str| t.contains(char::is_alphabetic);
        let n = Some(text).filter(|t| spelled(t)).and_then(as_number);
        n.map_or_else(|| text.to_string(), |n| self.counted.get(&n).cloned().unwrap_or_else(|| n.to_string()))
    }

    // ---- What she hears ----

    fn order(&self, text: &str) -> Option<String> {
        let all = tokens(text);
        if all.is_empty() {
            return None;
        }
        let known = |words: &[Token]| if words.len() <= WORDS { self.known(text, words) } else { None };
        // English words in a Hindi conversation are read by those who know English.
        if matches!(self.tongue, Tongue::Hindi | Tongue::Punjabi) && text.is_ascii() {
            return known(&all);
        }
        // "Jarvis" is not called in "जार्विस बन जाओ".
        if let Some(order) = self.orders.get(&join(&all)).filter(|o| o.starts_with("switch to ")) {
            return Some(order.clone());
        }
        // "हेनरी को फोन करो" and "llama a Henry" are about a friend.
        let there = crate::person::MAN == "Henry" && crate::person::current() == crate::person::Person::Jarvis;
        let his = |words: &str, from: usize, next: usize| {
            let marked = from == 0 || text[all[from - 1].to..all[from].from].contains([',', '.', '!', '?', '\u{964}']);
            there && self.his.contains(words) && if next == all.len() { marked } else { !self.lost.contains(&all[next].word) }
        };
        let person = |from: usize| {
            (1..=3).rev().find(|n| {
                let next = from + n;
                next <= all.len() && {
                    let words = join(&all[from..next]);
                    self.people.contains(&words) || his(&words, from, next)
                }
            })
        };
        // "Hey Autumn, ..."
        let mut starts = self.from_start(&all);
        // "Good morning, Autumn, ..."
        for from in starts.clone() {
            starts.extend((1..=3).map(|n| from + n).filter(|to| *to < all.len() && GREETINGS.contains(&join(&all[from..*to]))));
        }
        if let Some((from, n)) = starts.into_iter().find_map(|i| Some((i, person(i)?))) {
            let rest = &all[from + n..];
            let Some(first) = rest.first() else { return Some("Autumn".into()) };
            return Some(format!("Autumn, {}", known(rest).as_deref().unwrap_or(text[first.from..].trim())));
        }
        // "..., Autumn, please."
        let last = self.from_end(&all).into_iter().find_map(|end| (1..=3).filter(|n| *n < end).find(|n| person(end - n) == Some(*n)).map(|n| end - n));
        // "को बंद करो" is the end of something longer if no name stands before it.
        if last.is_none() && self.lost.contains(&all[0].word) {
            return None;
        }
        let Some(at) = last else { return known(&all) };
        let (rest, called) = (&all[..at], all[at].from);
        if text[rest[at - 1].to..called].contains([',', '.', '!', '?', '\u{964}']) {
            let same = || text[..called].trim().trim_end_matches(',').to_string();
            return Some(format!("Autumn, {}", known(rest).unwrap_or_else(same)));
        }
        // Without a mark before the name, somebody may be talking about her.
        known(&all).or_else(|| Some(format!("Autumn, {}", known(rest)?)))
    }

    /// Where the words can begin if some at the beginning mean nothing.
    fn from_start(&self, all: &[Token]) -> Vec<usize> {
        let mut found = vec![0];
        while let Some(n) = found.last().and_then(|&i| filler(&all[i..], false, &self.fillers)) {
            found.push(found[found.len() - 1] + n);
        }
        found
    }

    /// The same for the end.
    fn from_end(&self, all: &[Token]) -> Vec<usize> {
        self.without(all, &self.fillers)
    }

    fn without(&self, all: &[Token], fillers: &HashSet<String>) -> Vec<usize> {
        let mut found = vec![all.len()];
        while let Some(n) = found.last().and_then(|&i| filler(&all[..i], true, fillers)) {
            found.push(found[found.len() - 1] - n);
        }
        found
    }

    /// The order that these words are, with or without what means nothing at both
    /// ends of them.
    fn known(&self, text: &str, all: &[Token]) -> Option<String> {
        if let Some(order) = self.player(text, all) {
            return Some(order);
        }
        // "Mais la musique..." is no order to play some.
        let sure = |o: &String| o != "play" || !self.from_start(all).last().and_then(|&i| all.get(i)).is_some_and(|w| matches!(w.word.as_str(), "mais" | "mes" | "met"));
        let twin = || self.twin(all).and_then(|t| self.best(text, &t)).filter(sure);
        let found = self.best(text, all).or_else(twin);
        // "Stop! Stop!" is said by those who mean it.
        let core = self.core(all);
        let half = |n: usize| (core.len().is_multiple_of(n) && core.len() > n && core.chunks(n).all(|c| c.iter().map(|t| &t.word).eq(core[..n].iter().map(|t| &t.word)))).then(|| &core[..n]);
        found.or_else(|| (1..=3).find_map(half).and_then(|few| self.best(text, few))).or_else(|| self.halt(text, all))
    }

    /// The words without what means nothing at both ends.
    fn core<'a>(&self, all: &'a [Token]) -> &'a [Token] {
        let (from, to) = (self.from_start(all).last().copied().unwrap_or(0), self.from_end(all).last().copied().unwrap_or(all.len()));
        all.get(from..to).unwrap_or(all)
    }

    /// "Mets en pause sur YouTube" is about the video that is playing, and not
    /// about one with this name.
    fn player(&self, text: &str, all: &[Token]) -> Option<String> {
        const PLAYER: &[&str] = &["pause", "play", "next video", "previous video", "play the first video", "next song", "previous song", "stop the music", "skip ad", "full screen", "exit full screen", "volume up", "volume down", "full volume", "make it louder", "make it quieter", "mute", "unmute"];
        /// "Pon la música en YouTube" is a wish for some music.
        const SOUGHT: &[&str] = &["musique", "música", "गाना", "गाने", "म्यूज़िक", "वीडियो", "ਗਾਣਾ", "ਗਾਣੇ", "ਮਿਊਜ਼ਿਕ", "ਵੀਡੀਓ", "ਵੀਡਿਓ"];
        let first = matches!(self.tongue, Tongue::Hindi | Tongue::Punjabi);
        let site = |w: &[Token]| if first { w.split_last().map(|(at, name)| (at, name)) } else { w.split_first() }.is_some_and(|(at, name)| self.at.contains(&at.word) && self.names.get(&join(name)).is_some_and(|n| n == "YouTube"));
        let (from, n) = (0..all.len()).find_map(|i| (2..=3).find(|n| i + n <= all.len() && site(&all[i..i + n])).map(|n| (i, n)))?;
        let rest = [&all[..from], &all[from + n..]].concat();
        let order = self.best(text, &rest)?;
        let some = || order == "play" && rest.iter().any(|t| SOUGHT.iter().any(|w| plain(w) == t.word));
        ((PLAYER.contains(&order.as_str()) && !some()) || order.starts_with("set the volume to ")).then_some(order)
    }

    /// "Non, arrête tout de suite !", "Espera, espera, para": only words that mean
    /// stop, wait or no, and some that change nothing. If there is one word more,
    /// it is something else: "Arrête la musique".
    fn halt(&self, text: &str, all: &[Token]) -> Option<String> {
        #[derive(Clone, Copy, Default)]
        struct Seen<'a> {
            stop: Option<&'a str>,
            wait: bool,
            no: bool,
            yes: bool,
            moment: bool,
        }
        fn read<'a>(t: &'a Table, text: &str, all: &[Token], at: usize, seen: Seen<'a>) -> Option<Seen<'a>> {
            if at == all.len() {
                return Some(seen);
            }
            (1..=(all.len() - at).min(6)).rev().find_map(|n| {
                let words = join(&all[at..at + n]);
                let close = |i: usize| i > 0 && i < all.len() && text[all[i - 1].to..all[i].from].trim().is_empty();
                let mut now = seen;
                match t.orders.get(&words).map(String::as_str) {
                    // "No quiero parar" and "ਨਾ ਰੁਕੋ" say the opposite.
                    Some("stop" | "cancel" | "never mind" | "wait" | "hold on") if seen.no && close(at) && (["parar", "cancelar", "esperar", "arreter", "annuler"].contains(&words.as_str()) || (["ना", "न", "ਨਾ"].contains(&all[at - 1].word.as_str()) && (at < 2 || all[at - 2].word != all[at - 1].word))) => return None,
                    Some(o @ ("stop" | "cancel" | "never mind")) => now.stop = now.stop.filter(|s| *s == "stop" || o != "stop").or(Some(o)),
                    Some("wait" | "hold on") => now.wait = true,
                    // "रुको ना" only asks for it nicely.
                    Some("no") if close(at) && ["ना", "ਨਾ"].contains(&words.as_str()) => {}
                    Some("no" | "not now") => now.no = true,
                    Some("yes") => now.yes = true,
                    _ if t.fillers.contains(&words) || t.beside.contains(&words) || t.people.contains(&words) || t.his.contains(&words) => {}
                    _ if t.moment.contains(&words) => now.moment = true,
                    _ => return None,
                }
                read(t, text, all, at + n, now)
            })
        }
        let seen = (all.len() <= 14).then(|| read(self, text, all, 0, Seen::default())).flatten()?;
        let order = match seen {
            Seen { stop: Some(order), .. } => order,
            Seen { wait: true, no: true, .. } => "no, wait",
            Seen { wait: true, .. } => "wait",
            // "हाँ नहीं" is unclear.
            Seen { no: true, yes: false, moment: false, .. } => "no",
            _ => return None,
        };
        Some(order.to_string())
    }

    fn refusal(&self, text: &str) -> Option<bool> {
        let all = tokens(text);
        let phrase = |at: usize, set: &HashSet<String>| (1..=(all.len() - at).min(6)).rev().find(|&n| set.contains(&join(&all[at..at + n])));
        let marked = |i: usize| i >= all.len() || !text[all[i - 1].to..all[i].from].trim().is_empty();
        let (mut at, mut fine) = (0, false);
        // "Ok, mais ne l'envoie pas", "No hay problema, pero no lo mandes".
        while at < all.len() {
            let n = phrase(at, &self.fine).inspect(|_| fine = true);
            let Some(n) = n.or_else(|| phrase(at, &self.before)).or_else(|| filler(&all[at..], false, &self.fillers)).or_else(|| ["ok", "okay", "yes", "yeah", "sure"].contains(&all[at].word.as_str()).then_some(1)) else { break };
            // "Para nada" and "stop" with a no behind it.
            if self.order_at(&all, at).is_some_and(|(o, long)| long > n && matches!(o, "no" | "not now")) {
                break;
            }
            at += n;
            // "ठीक है ना, ..." asks for a yes.
            if at < all.len() && ["ना", "ਨਾ"].contains(&all[at].word.as_str()) && !marked(at) && marked(at + 1) {
                at += 1;
            }
        }
        let rest = &all[at..];
        let order = self.order_at(&all, at).is_some_and(|(o, n)| matches!(o, "no" | "not now") || (matches!(o, "never mind" | "cancel") && marked(at + n)));
        // Those who speak drop the "ne": "Envoie pas ça". But "pourquoi pas" agrees.
        let short = || {
            const NOT: &[&str] = &["pourquoi", "je", "j", "tu", "il", "elle", "on", "nous", "vous", "ils", "elles", "c", "ca", "ce", "sais", "suis", "ai", "est", "y", "un", "au"];
            self.tongue == Tongue::French && rest.iter().take(3).position(|t| t.word == "pas").is_some_and(|i| i > 0 && !NOT.contains(&rest[0].word.as_str()))
        };
        // "ये मत भेजो", but not "भेज दो ना" and "ठीक है ना, भेज दो".
        let inside = || {
            let mut end = rest.len();
            while let Some(n) = (1..=end.min(3)).rev().find(|n| { let w = join(&rest[end - n..end]); (self.beside.contains(&w) && !self.refuse.contains(&w)) || self.moment.contains(&w) || self.fillers.contains(&w) }) {
                end -= n;
            }
            let rest = &rest[..end];
            let last = rest.last().map_or("", |t| t.word.as_str());
            // As it is compared.
            const NAHIN: &str = "ਨਹੀ\u{A70}";
            let not = |i: usize| match rest[i].word.as_str() {
                "मत" => true,
                "ना" | "न" | "ਨਾ" => !marked(at + i + 1),
                // "वह नहीं आया" is no refusal.
                "नहीं" | "नही" | NAHIN => rest.len() < 6 && ["ना", "ਣਾ", "ਨਾ", "चाहिए", "ਚਾਹੀਦਾ"].iter().any(|e| last.ends_with(e)),
                _ => false,
            };
            let ends = rest.len() < 4 && ["नहीं", "नही", NAHIN].contains(&last);
            // "भेजना मत", "ਭੇਜਿਓ ਨਾ", but "ਭੇਜ ਦਿਓ ਨਾ" asks for it.
            let late = || rest.len() > 1 && rest.len() < 5 && (last == "मत" || (last == "ਨਾ" && ["ਿਓ", "ੀ\u{A70}"].iter().any(|e| rest[rest.len() - 2].word.ends_with(e)) && rest[rest.len() - 2].word != "ਦਿਓ"));
            matches!(self.tongue, Tongue::Hindi | Tongue::Punjabi) && (ends || late() || (0..rest.len().saturating_sub(1)).any(|i| (i < 3 || i + 2 == rest.len()) && not(i)))
        };
        let no = !rest.is_empty() && (order || phrase(at, &self.refuse).is_some() || short() || inside());
        if no { Some(true) } else { fine.then_some(false) }
    }

    /// The longest order that begins here, and how many words it has.
    fn order_at(&self, all: &[Token], at: usize) -> Option<(&str, usize)> {
        (1..=(all.len() - at).min(6)).rev().find_map(|n| Some((self.orders.get(&join(&all[at..at + n]))?.as_str(), n)))
    }

    /// The same words with another verb at the beginning that sounds like this one.
    /// A recogniser writes "mais" for "mets", and "has" for "haz".
    fn twin(&self, all: &[Token]) -> Option<Vec<Token>> {
        if self.tongue == Tongue::French && all.iter().any(|t| t.word == "voie") {
            return Some(all.iter().cloned().map(|t| if t.word == "voie" { Token { word: "voix".into(), ..t } } else { t }).collect());
        }
        let at = self.from_start(all).last().copied()?;
        let word = all.get(at)?.word.as_str();
        let other: std::borrow::Cow<str> = match (self.tongue, word) {
            (Tongue::French, "mais" | "met" | "mes" | "mettre") => "mets".into(),
            (Tongue::French, "soit" | "soie" | "soient") => "sois".into(),
            (Tongue::French, w) if w.len() > 4 && w.is_ascii() => w.strip_suffix("es").or_else(|| w.strip_suffix("er")).map(|w| format!("{w}e"))?.into(),
            (Tongue::Spanish, "habre" | "abres") => "abre".into(),
            (Tongue::Spanish, "has" | "as" | "ase") => "haz".into(),
            (Tongue::Spanish, "sierra" | "cierras") => "cierra".into(),
            (Tongue::Spanish, "be") => "ve".into(),
            _ => return None,
        };
        let mut all = all.to_vec();
        all[at].word = other.into_owned();
        Some(all)
    }

    fn best(&self, text: &str, all: &[Token]) -> Option<String> {
        let (starts, ends) = (self.from_start(all), self.from_end(all));
        let mut best: Option<((usize, usize), String)> = None;
        for &a in &starts {
            for &b in ends.iter().filter(|b| **b > a) {
                let words = &all[a..b];
                let exact = self.orders.get(&join(words)).map(|o| (words.len(), o.clone()));
                let Some((fixed, order)) = exact.or_else(|| self.shaped(text, words)) else { continue };
                // The one with most words of its own is meant, and then the longest.
                let worth = (fixed, words.len());
                if best.as_ref().is_none_or(|(w, _)| worth > *w) {
                    best = Some((worth, order));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// An order with something in it, and how many words of it are its own.
    fn shaped(&self, text: &str, words: &[Token]) -> Option<(usize, String)> {
        let near = [words.first(), words.last()].into_iter().flatten().filter_map(|w| self.ends.get(&w.word)).chain(self.ends.get("")).flatten();
        let mut best: Option<(usize, usize, Option<String>)> = None;
        for s in near.map(|i| &self.shapes[*i]) {
            let free = s.words.iter().filter(|w| matches!(w, Want::Slot((Kind::Words, _)))).count();
            if best.as_ref().is_some_and(|b| (b.0, b.1) >= (s.fixed, usize::MAX - free)) {
                continue;
            }
            let mut caught = Vec::new();
            // "Open a book" is no order to open a drawing.
            let draws = matches!(s.english.first(), Some(Piece::Text(t)) if t.starts_with("draw "));
            let drawing = |c: &(Slot, String)| c.0.0 == Kind::Part && ["a ", "an ", "the "].iter().any(|a| c.1.starts_with(a));
            if self.matches(&s.words, words, text, s.typed, &mut caught) && (draws || !caught.iter().any(drawing)) && !caught.iter().any(|((kind, _), words)| *kind == Kind::Words && self.is_more(words, &s.english, s.typed)) {
                let one = |p: &Piece| match p {
                    Piece::Text(t) => t.clone(),
                    Piece::Slot(s) => caught.iter().find(|c| c.0 == *s).map(|c| c.1.clone()).unwrap_or_default(),
                };
                // Without this, a simpler one would take the sentence.
                let clear = !self.is_other(&s.english, &caught);
                best = Some((s.fixed, usize::MAX - free, clear.then(|| s.english.iter().map(one).collect())));
            }
        }
        best.and_then(|b| Some((b.0, b.2?)))
    }

    /// The words are those of the order, but something else is meant. The AI has to
    /// read it.
    fn is_other(&self, english: &[Piece], caught: &[(Slot, String)]) -> bool {
        let Some(Piece::Text(order)) = english.first() else { return false };
        let words = caught.iter().find(|c| c.0.0 == Kind::Words).map(|c| tokens(&c.1)).unwrap_or_default();
        let is = |set: &HashSet<String>, t: Option<&Token>| t.is_some_and(|t| set.contains(&t.word));
        let number = |t: &Token| t.word.bytes().all(|b| b.is_ascii_digit()) || self.numbers.contains_key(&t.word) || ["media", "cuarto"].contains(&t.word.as_str());
        match order.as_str() {
            // "Busca la factura en el escritorio": a private file is nothing for the web.
            "search " | "search for " => caught.iter().any(|c| c.0.0 == Kind::Part && is_here(&c.1)) || words.iter().any(|t| self.files.contains(&t.word)) || self.is_in(&words, false),
            // "Teclea hola en el bloc de notas."
            "type " => self.is_in(&words, true),
            // The video before this one. No key goes there.
            "play " => words.len() < 6 && words.iter().any(|t| ["anterior", "precedente", "पिछला", "पिछली", "ਪਿਛਲਾ", "ਪਿਛਲੀ"].contains(&t.word.as_str())) && words.iter().any(|t| ["video", "वीडियो", "ਵੀਡੀਓ", "ਵੀਡਿਓ"].contains(&t.word.as_str())),
            // "Recuérdame en 2 horas y media llamar a Ana" would ring too early.
            "remind me in " => self.tongue == Tongue::Spanish && words.first().is_some_and(|t| t.word == "y" || (t.word == "con" && words.get(1).is_some_and(number))),
            // "Cómo llegar a ser médico", "पैसे कमाने का रास्ता".
            "give me directions to " => match self.tongue {
                Tongue::Hindi | Tongue::Punjabi => words.last().is_some_and(|t| t.word.ends_with("ने") || t.word.ends_with('ਣ')) || is(&self.nowhere, words.last()),
                _ => words.iter().take(3).any(|t| self.nowhere.contains(&t.word)),
            },
            _ => false,
        }
    }

    /// "... en el escritorio", "डेस्कटॉप पर ...": the name of a folder or a program is
    /// at one end. In a text to be typed, a site can be meant as well.
    fn is_in(&self, words: &[Token], typed: bool) -> bool {
        /// As they are compared. "Close my computer" has to be no order to close This PC,
        /// so they are not among the names.
        const COMPUTER: &[&str] = &["mon ordinateur", "l ordinateur", "mon pc", "le pc", "कंप्यूटर", "मेरे कंप्यूटर", "ਕੰਪਿਊਟਰ", "ਮੇਰੇ ਕੰਪਿਊਟਰ"];
        let first = matches!(self.tongue, Tongue::Hindi | Tongue::Punjabi);
        // "Je suis sur YouTube" is a message, but nobody writes one "in" WhatsApp.
        let place = |n: &str| is_here(n) && (!typed || sites::named(n).is_none() || matches!(n, "WhatsApp" | "Telegram" | "Gmail"));
        let here = |w: &[Token]| COMPUTER.contains(&join(w).as_str()) || self.catch(Kind::Part, w, "", (false, false), false).is_some_and(|n| place(&n));
        (0..words.len()).filter(|&i| self.at.contains(&words[i].word)).any(|i| {
            if first {
                (1..=self.longest.min(i)).any(|n| i - n < 2 && here(&words[i - n..i]))
            } else {
                (1..=self.longest).any(|n| i + n < words.len() && ((i == 0 && !typed) || i + n + 1 == words.len()) && here(&words[i + 1..=i + n]))
            }
        })
    }

    /// "Cats and send me the best picture" is more than what to search for, "not"
    /// means the opposite, and "a poem" is not what is to be typed.
    fn is_more(&self, words: &str, english: &[Piece], typed: bool) -> bool {
        let all = tokens(words);
        let has = |set: &HashSet<String>, t: Option<&Token>| t.is_some_and(|t| set.contains(&t.word));
        let verb_last = matches!(self.tongue, Tongue::Hindi | Tongue::Punjabi);
        let second = |i: usize| has(&self.and, all.get(i)) && has(&self.verbs, if verb_last { i.checked_sub(1).and_then(|i| all.get(i)) } else { all.get(i + 1) });
        let not = has(&self.not, if verb_last { all.last() } else { all.first() });
        let work = typed && (all.iter().take(3).any(|t| self.works.contains(&t.word)) || (verb_last && has(&self.works, all.last())));
        // "टाइप करो हेलो और एंटर दबाओ": here the second verb is the last word. But bread
        // and milk are only brought in a reminder.
        let reminds = matches!(english.first(), Some(Piece::Text(t)) if t.starts_with("remind "));
        let ends = verb_last && !reminds && has(&self.verbs, all.last()) && all.iter().any(|t| self.and.contains(&t.word));
        // "Tape bonjour, appuie sur entrée."
        let enters = typed && self.press.iter().all(|set| all.iter().any(|t| set.contains(&t.word)));
        not || work || ends || enters || (0..all.len()).any(second)
    }

    fn matches(&self, wants: &[Want], words: &[Token], text: &str, typed: bool, caught: &mut Vec<(Slot, String)>) -> bool {
        let Some((first, rest)) = wants.split_first() else { return words.is_empty() };
        if words.len() < wants.len() {
            return false;
        }
        let slot = match first {
            Want::Word(w) => return words[0].word == *w && self.matches(rest, &words[1..], text, typed, caught),
            Want::Slot(s) => *s,
        };
        let most = words.len() - rest.len();
        let most = if slot.0 == Kind::Words { most } else { most.min(self.longest) };
        for n in (1..=most).rev() {
            let Some(found) = self.catch(slot.0, &words[..n], text, (caught.is_empty() && !typed, rest.is_empty()), typed) else { continue };
            caught.push((slot, found));
            if self.matches(rest, &words[n..], text, typed, caught) {
                return true;
            }
            caught.pop();
        }
        false
    }

    fn catch(&self, kind: Kind, words: &[Token], text: &str, edge: (bool, bool), typed: bool) -> Option<String> {
        /// Before a name in Spanish and French.
        const ARTICLES: &[&str] = &["el", "la", "los", "las", "un", "una", "mi", "mis", "le", "les", "l", "une", "mon", "ma", "mes"];
        match kind {
            Kind::Part => {
                let name = |w: &[Token]| self.names.get(&join(w)).cloned();
                let bare = || words.split_first().filter(|(w, _)| matches!(self.tongue, Tongue::Spanish | Tongue::French) && ARTICLES.contains(&w.word.as_str())).and_then(|w| name(w.1));
                name(words).or_else(bare)
            }
            Kind::Number => match words {
                [one] if one.word.bytes().all(|b| b.is_ascii_digit()) => one.word.parse::<u32>().ok(),
                _ => self.numbers.get(&join(words)).copied(),
            }
            .map(|n| n.to_string()),
            Kind::Words => {
                // "Please" is no part of what is to be searched. What is to be typed can begin with "okay" and end with "thanks".
                let from = if edge.0 { self.from_start(words).last().copied().unwrap_or(0) } else { 0 };
                let to = if edge.1 { self.without(words, if typed { &self.polite } else { &self.fillers }).last().copied().unwrap_or(words.len()) } else { words.len() };
                let words = words.get(from..to).filter(|w| !w.is_empty()).unwrap_or(words);
                Some(text[words.first()?.from..words.last()?.to].to_string())
            }
        }
    }
}

/// A folder, a program or a page of the settings: nothing where the web can be
/// searched. What can be drawn has no place at all.
fn is_here(name: &str) -> bool {
    let drawn = ["a ", "an ", "the "].iter().any(|a| name.starts_with(a));
    !drawn && !matches!(name, "Chrome" | "Edge" | "Firefox" | "Brave") && !sites::named(name).is_some_and(|s| s.is_searched())
}

/// How many words of a filler are at the beginning, or at the end.
fn filler(all: &[Token], end: bool, fillers: &HashSet<String>) -> Option<usize> {
    (1..=all.len().min(4)).rev().find(|&n| fillers.contains(&join(if end { &all[all.len() - n..] } else { &all[..n] })))
}

fn first_word(text: &str) -> &str {
    text.split(' ').next().unwrap_or_default()
}

/// Curly apostrophes are only another way to write them.
fn even(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains(['\u{2018}', '\u{2019}']) { text.replace(['\u{2018}', '\u{2019}'], "'").into() } else { text.into() }
}

/// What stands in the places of this line, if the text is of this form.
fn fit<'a>(line: &[Piece], text: &'a str) -> Option<Vec<(Slot, &'a str)>> {
    // Most lines are ruled out by their end already.
    if let Some(Piece::Text(end)) = line.last()
        && !text.ends_with(end.as_str())
    {
        return None;
    }
    let (mut rest, mut caught) = (text, Vec::<(Slot, &str, bool)>::new());
    let mut open: Option<(Slot, bool)> = None;
    let mut quoted = false;
    for (i, p) in line.iter().enumerate() {
        match p {
            Piece::Slot(s) => open = Some((*s, quoted)),
            Piece::Text(t) => {
                quoted = t.ends_with(['"', '\u{201C}']);
                let Some((slot, in_quotes)) = open.take() else {
                    rest = rest.strip_prefix(t.as_str())?;
                    continue;
                };
                let last = i + 1 == line.len();
                let at = if last { rest.len().checked_sub(t.len()).filter(|_| rest.ends_with(t.as_str()))? } else { rest.find(t.as_str())? };
                caught.push((slot, &rest[..at], in_quotes));
                rest = &rest[at + t.len()..];
            }
        }
    }
    match open {
        Some((slot, _)) => caught.push((slot, rest, false)),
        None if !rest.is_empty() => return None,
        None => {}
    }
    // This takes longest, so it comes last.
    caught.into_iter().map(|(slot, text, quoted)| Some((slot, suits(slot.0, text, quoted)?))).collect()
}

/// The same as `pc::as_number`, but that one tries a hundred numbers each time.
fn as_number(text: &str) -> Option<u32> {
    static WORDS: LazyLock<HashMap<String, u32>> = LazyLock::new(|| {
        let mut all: HashMap<_, _> = (0..100).map(|n| (pc::number(n).replace('-', " "), n)).collect();
        all.extend(["a hundred", "one hundred", "hundred"].map(|w| (w.to_string(), 100)));
        all
    });
    let plain = text.trim().trim_end_matches('%').replace('-', " ");
    plain.trim().parse().ok().or_else(|| WORDS.get(plain.trim()).copied())
}

/// Another sentence is not caught, except in quotation marks.
fn suits(kind: Kind, text: &str, quoted: bool) -> Option<&str> {
    if text.is_empty() || text.trim().len() != text.len() {
        return None;
    }
    let number = |t: &str| t.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b',')) || (t.len() < 20 && as_number(t).is_some());
    let one = || !text.contains(['.', '!', '?', '\u{2026}', '\u{964}', '\n']) || sentences(text).len() == 1;
    let fine = match kind {
        Kind::Number => number(text),
        Kind::Part => one(),
        Kind::Words => quoted || one(),
    };
    fine.then_some(text)
}

/// Between these stand words that are not hers.
const OPEN: char = '\u{E000}';
const SHUT: char = '\u{E001}';

fn kept(words: &str) -> String {
    format!("{OPEN}{words}{SHUT}")
}

/// Where each sentence begins and ends. A new line begins a new one as well. What
/// stands in quotation marks belongs to the sentence around it.
fn sentences(text: &str) -> Vec<(usize, usize)> {
    const SHORT: &[&str] = &["Dr", "Mr", "Mrs", "Ms", "St", "vs", "e.g", "i.e", "etc"];
    let (mut all, mut from) = (Vec::new(), 0);
    let mut add = |from: usize, to: usize| {
        let part = &text[from..to];
        let begin = from + part.len() - part.trim_start().len();
        if !part.trim().is_empty() {
            all.push((begin, begin + part.trim().len()));
        }
    };
    let mut quoted = 0;
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        if i < quoted {
            continue;
        }
        let ends = match c {
            '"' | '\u{201C}' => {
                let line = text[end..].lines().next().unwrap_or_default();
                quoted = line.find(if c == '"' { '"' } else { '\u{201D}' }).map_or(0, |n| end + n);
                // The closing mark is not to open another quotation.
                if quoted > 0 && c == '"' {
                    quoted += 1;
                }
                false
            }
            '\n' => true,
            '.' | '!' | '?' | '\u{2026}' | '\u{964}' => {
                let rest = &text[end..];
                let word = text[from..i].rsplit(char::is_whitespace).next().unwrap_or_default();
                let next = rest.trim_start().chars().next();
                rest.starts_with(char::is_whitespace) && next.is_some_and(|c| !c.is_lowercase()) && !(c == '.' && SHORT.contains(&word))
            }
            _ => false,
        };
        if ends {
            add(from, end);
            from = end;
        }
    }
    add(from, text.len());
    all
}

// ---- Words to compare ----

/// A word as it is compared, and where it stands in the text.
#[derive(Clone)]
struct Token {
    word: String,
    from: usize,
    to: usize,
}

fn join(all: &[Token]) -> String {
    all.iter().map(|t| t.word.as_str()).collect::<Vec<_>>().join(" ")
}

fn plain(text: &str) -> String {
    join(&tokens(text))
}

/// The words without case, marks, accents and what recognisers write now in this
/// way and now in that one.
fn tokens(text: &str) -> Vec<Token> {
    let mut all: Vec<Token> = Vec::new();
    let mut open = false;
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        if is_sign(c) {
            // It belongs to the letter before it, and says nothing here.
            if let Some(last) = all.last_mut().filter(|_| open) {
                last.to = end;
            }
        } else if c.is_alphanumeric() || is_virama(c) {
            if !open {
                all.push(Token { word: String::new(), from: at, to: end });
                open = true;
            }
            if let Some(last) = all.last_mut() {
                last.to = end;
                c.to_lowercase().for_each(|c| bare(c, &mut last.word));
            }
        } else {
            open = false;
        }
    }
    all.retain(|t| !t.word.is_empty());
    all
}

/// Nukta, addak, loose accents, and letters that nobody sees.
fn is_sign(c: char) -> bool {
    matches!(c, '\u{93C}' | '\u{A3C}' | '\u{A71}' | '\u{300}'..='\u{36F}' | '\u{200B}'..='\u{200D}' | '\u{FE0F}' | '\u{FEFF}')
}

/// It joins two consonants, as in "स्टॉप".
fn is_virama(c: char) -> bool {
    matches!(c, '\u{94D}' | '\u{A4D}')
}

/// A small letter without what stands above or below it.
fn bare(c: char, out: &mut String) {
    let digit = |zero: u32| char::from_digit(c as u32 - zero, 10).unwrap_or(c);
    out.push(match c {
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        'ý' | 'ÿ' => 'y',
        'œ' => return out.push_str("oe"),
        'æ' => return out.push_str("ae"),
        // Letters with a nukta of their own.
        '\u{929}' => '\u{928}',
        '\u{931}' => '\u{930}',
        '\u{934}' => '\u{933}',
        '\u{958}' => '\u{915}',
        '\u{959}' => '\u{916}',
        '\u{95A}' => '\u{917}',
        '\u{95B}' => '\u{91C}',
        '\u{95C}' => '\u{921}',
        '\u{95D}' => '\u{922}',
        '\u{95E}' => '\u{92B}',
        '\u{95F}' => '\u{92F}',
        '\u{A33}' => '\u{A32}',
        '\u{A36}' => '\u{A38}',
        '\u{A59}' => '\u{A16}',
        '\u{A5A}' => '\u{A17}',
        '\u{A5B}' => '\u{A1C}',
        '\u{A5E}' => '\u{A2B}',
        // The sounds through the nose are often mixed up.
        '\u{901}' => '\u{902}',
        '\u{A01}' | '\u{A02}' => '\u{A70}',
        '\u{966}'..='\u{96F}' => digit(0x966),
        '\u{A66}'..='\u{A6F}' => digit(0xA66),
        _ => c,
    });
}

// ---- Words to be spoken ----

/// The text cut into words and marks, without any phonemes yet. Together, with
/// the spaces, they are the text. A mark before or after a word stands alone, and
/// "3.5" or "l'eau" are one word.
pub fn split(text: &str) -> Vec<Sound> {
    let mark = |c: char| ".,!?;:\u{2026}\u{964}\u{965}\"'\u{2018}\u{2019}\u{201C}\u{201D}\u{AB}\u{BB}\u{2039}\u{203A}()[]{}\u{BF}\u{A1}*\u{2013}\u{2014}".contains(c);
    let sound = |t: &str| Sound { text: t.to_string(), phonemes: String::new(), whitespace: false };
    let mut all: Vec<Sound> = Vec::new();
    for part in text.split_inclusive(char::is_whitespace) {
        let space = part.chars().next_back().filter(|c| c.is_whitespace());
        let part = &part[..part.len() - space.map_or(0, char::len_utf8)];
        let word = part.trim_start_matches(mark);
        let (open, word) = (&part[..part.len() - word.len()], word.trim_end_matches(mark));
        all.extend(alike(open).chain([word].into_iter().filter(|w| !w.is_empty())).chain(alike(&part[open.len() + word.len()..])).map(sound));
        match space {
            None => {}
            // `whitespace` stands for one byte. Few spaces are longer.
            Some(c) if c.len_utf8() > 1 => all.push(sound(c.encode_utf8(&mut [0; 4]))),
            Some(_) => match all.last_mut().filter(|s| !s.whitespace && !part.is_empty()) {
                Some(last) => last.whitespace = true,
                None => all.push(Sound { whitespace: true, ..sound("") }),
            },
        }
    }
    all
}

/// "?!" and "..." are one mark, and "।\u{201D}" are two.
fn alike(marks: &str) -> impl Iterator<Item = &str> {
    let kind = |c: char| if ".!?\u{2026}\u{964}\u{965}".contains(c) { 0 } else { c as u32 };
    let mut rest = marks;
    std::iter::from_fn(move || {
        let first = kind(rest.chars().next()?);
        let (one, more) = rest.split_at(rest.find(|c| kind(c) != first).unwrap_or(rest.len()));
        rest = more;
        Some(one)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::company::Company;
    use crate::trouble::{Kind as Why, Trouble};
    use crate::{apps, chat, local, steer, stencils};

    const ENGLISH: &str = include_str!("english.txt");
    const FILES: [(&str, &str); 4] = [("hi", include_str!("hi.txt")), ("pa", include_str!("pa.txt")), ("es", include_str!("es.txt")), ("fr", include_str!("fr.txt"))];

    /// Some Hindi, whatever is in the real file.
    const SOME: &str = "
        # A comment
        [says]
        I'm listening. => मैं सुन {रहा|रही} हूँ।
        Good morning. => सुप्रभात।
        Okay. => ठीक है।
        Okay. I speak {} now. => ठीक है। अब मैं {} में {बोलूँगा|बोलूँगी}।
        Opened {}. => {} खोल दिया।
        Opened {} in a new tab. => {} नए टैब में खोल दिया।
        Clicked {*}. => {*} पर क्लिक किया।
        {} and {} => {} और {}
        {} minutes => {} मिनट
        {n} percent, and it's charging. => {n} प्रतिशत, और चार्ज हो रहा है।
        Timer: {}. => टाइमर: {}।
        It's {}. => अभी {} है।
        {n} {n2} in the morning => सुबह के {n} बजकर {n2} मिनट
        {}, the {n}th of {} => {}, {n} {2}
        Run \"{*}\" in {} => {} में \"{*}\" चलाएँ
        Hindi => हिंदी
        Untranslated. =>
        [orders]
        stop => रुको | रुक जाओ | स्टॉप
        open {} => {} खोलो | {} खोल दो | {} ओपन करो
        search for {*} => {*} सर्च करो | {*} खोजो
        search {} for {*} => {} पर {*} सर्च करो
        set a timer for {n} minutes => {n} मिनट का टाइमर लगाओ
        type {*} => टाइप करो {*}
        [names]
        Autumn => ऑटम | ऑटम्न
        YouTube => यूट्यूब | यू ट्यूब
        Calculator => कैलकुलेटर | कैल्कुलेटर
        Photos => फ़ोटो
        [numbers]
        5 => पाँच
        8 => आठ
        25 => पच्चीस
        46 => छियालीस
        [fillers]
        please => कृपया | प्लीज़
        hey => अरे | हे
        for me => मेरे लिए
    ";

    fn slots(pieces: &[Piece]) -> Vec<Slot> {
        let mut all: Vec<Slot> = pieces.iter().filter_map(|p| if let Piece::Slot(s) = p { Some(*s) } else { None }).collect();
        all.sort_unstable();
        all
    }

    fn some() -> Table {
        Table::new(Tongue::Hindi, SOME)
    }

    #[test]
    fn a_line_is_translated() {
        let t = some();
        for (english, hindi) in [
            ("I'm listening.", "मैं सुन रही हूँ।"),
            ("  I\u{2019}m listening. ", "मैं सुन रही हूँ।"),
            ("Opened Calculator.", "कैलकुलेटर खोल दिया।"),
            ("Opened Foo in a new tab.", "Foo नए टैब में खोल दिया।"),
            ("Opened Calculator and youtube.", "कैलकुलेटर और यूट्यूब खोल दिया।"),
            ("Opened Paint, Photos and YouTube.", "Paint, फ़ोटो और यूट्यूब खोल दिया।"),
            ("Clicked \u{201C}Good morning.\u{201D}.", "\u{201C}Good morning.\u{201D} पर क्लिक किया।"),
            ("Timer: 5 minutes.", "टाइमर: 5 मिनट।"),
            ("Timer: twenty-five minutes.", "टाइमर: पच्चीस मिनट।"),
            ("It's eight forty-six in the morning.", "अभी सुबह के आठ बजकर छियालीस मिनट है।"),
            ("It's Sunday, the 27th of December.", "अभी Sunday, 27 December है।"),
            ("90 percent, and it's charging.", "90 प्रतिशत, और चार्ज हो रहा है।"),
            ("Run \"echo Hi. There\" in Photos", "फ़ोटो में \"echo Hi. There\" चलाएँ"),
        ] {
            assert_eq!(t.say(english, false), hindi, "{english}");
            assert_eq!(t.say(english, false), hindi, "{english} once more");
        }
        assert_eq!((t.say("I'm listening.", true), t.say("Okay. I speak Hindi now.", true)), ("मैं सुन रहा हूँ।".into(), "ठीक है। अब मैं हिंदी में बोलूँगा।".into()));
    }

    #[test]
    fn several_sentences_are_translated_together_or_not_at_all() {
        let t = some();
        assert_eq!(t.say("Good morning. I'm listening.", false), "सुप्रभात। मैं सुन रही हूँ।");
        assert_eq!(t.say("Okay. I speak Hindi now. Good morning.", false), "ठीक है। अब मैं हिंदी में बोलूँगी। सुप्रभात।");
        assert_eq!(t.say("Good morning.\n\nOpened Photos.", false), "सुप्रभात।\n\nफ़ोटो खोल दिया।");
        assert_eq!(t.say("Okay. यह फ़ाइल मिट जाएगी।", false), "ठीक है। यह फ़ाइल मिट जाएगी।", "what the AI writes stays");
        for same in ["Good morning. The weather is nice.", "Untranslated.", "Bread and butter", "The 5 minutes", "Opened it. Then I closed it.", "It's", "Hello", "", " ", "यह ठीक है। वह भी।", "5 minutes"] {
            assert_eq!(t.say(same, false), same);
        }
        assert_eq!(to(Tongue::English, "Okay.", true), "Okay.");
    }

    #[test]
    fn an_order_is_understood() {
        let t = some();
        for (hindi, english) in [
            ("रुको", "stop"),
            ("रुको!", "stop"),
            ("रुको, रुको, रुको।", "stop"),
            ("  रुक   जाओ। ", "stop"),
            ("स्टॉप", "stop"),
            ("प्लीज़ यूट्यूब खोलो।", "open YouTube"),
            ("प्लीज यू ट्यूब खोलो", "open YouTube"),
            ("YouTube खोलो", "open YouTube"),
            ("फोटो खोल दो कृपया", "open Photos"),
            ("५ मिनट का टाइमर लगाओ", "set a timer for 5 minutes"),
            ("पांच मिनट का टाइमर लगाओ।", "set a timer for 5 minutes"),
            ("पच्चीस मिनट का टाइमर लगाओ मेरे लिए", "set a timer for 25 minutes"),
            ("प्लीज़ Lo-Fi गाने सर्च करो", "search for Lo-Fi गाने"),
            ("यूट्यूब पर Lo-Fi गाने सर्च करो", "search YouTube for Lo-Fi गाने"),
            ("टाइप करो आप कैसे हैं?", "type आप कैसे हैं"),
            ("ऑटम, रुको", "Autumn, stop"),
            ("अरे ऑटम यूट्यूब खोलो", "Autumn, open YouTube"),
            ("Hey Autumn, यूट्यूब खोलो", "Autumn, open YouTube"),
            ("यूट्यूब खोलो, ऑटम", "Autumn, open YouTube"),
            ("यूट्यूब खोलो ऑटम प्लीज़", "Autumn, open YouTube"),
            ("ऑटम्न", "Autumn"),
            ("जी, जार्विस", ""),
            ("ऑटम, आज मौसम कैसा है?", "Autumn, आज मौसम कैसा है?"),
            ("आज मौसम कैसा है, ऑटम?", "Autumn, आज मौसम कैसा है"),
            ("ऑटम मौसम सर्च करो", "Autumn, search for मौसम"),
            ("मुझे ऑटम", ""),
            ("Foo खोलो", ""),
            ("यूट्यूब मत खोलो", ""),
            ("यूट्यूब", ""),
            ("open youtube", ""),
            ("", ""),
            ("।", ""),
        ] {
            assert_eq!(t.order(hindi).unwrap_or_default(), english, "{hindi}");
        }
    }

    #[test]
    fn accents_do_not_matter() {
        let t = Table::new(Tongue::Spanish, "[orders]\nopen {} => abre {} | ábreme {}\nmake it louder => súbelo\nsearch for {*} => busca {*}\n[names]\nCalculator => calculadora\nJarvis => Yarvis\n[fillers]\nplease => por favor");
        for (spanish, english) in [
            ("¡Subelo!", "make it louder"),
            ("Su\u{301}belo por favor", "make it louder"),
            ("Por favor, abre la calculadora.", "open Calculator"),
            ("Yarvis, ÁBREME LA CALCULADORA", "Autumn, open Calculator"),
            ("Busca recetas de pan, por favor", "search for recetas de pan"),
            ("Yarvis busca el niño", "Autumn, search for el niño"),
        ] {
            assert_eq!(t.order(spanish).as_deref(), Some(english), "{spanish}");
        }
    }

    #[test]
    fn nothing_makes_it_panic() {
        let t = some();
        let odd = ["\u{1F642}", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} खोलो", "\u{301}", "\u{93C}\u{93C}", "\u{94D}", "{", "}", "{}", "{*} => {n}", "Opened .", "Opened \u{1F642}.", "ऑटम\u{1F642}", "\u{A0}\u{2003}", "\n", "\0", ". . .", "It's .",
            "“", "\"\"", "İstanbul ẞ", "ऑटम ऑटम ऑटम", "प्लीज़", "प्लीज़ प्लीज़", "मेरे लिए मेरे लिए", "सर्च करो", "प्लीज़ सर्च करो", "a\u{2028}b", "99999999999999999999 मिनट का टाइमर लगाओ"];
        for a in odd {
            for b in odd {
                for text in [format!("{a}{b}"), format!("{a} {b}"), format!("Opened {a} and {b}. {a}"), format!("{b} यूट्यूब {a} सर्च करो")] {
                    let _ = (t.say(&text, true), t.order(&text), sum(&split(&text)));
                    for l in Tongue::ALL {
                        let _ = (to(l, &text, false), from(l, &text));
                    }
                }
            }
        }
        let long = "यूट्यूब और ".repeat(2000);
        assert_eq!(t.order(&long), None);
        assert_eq!(t.say(&long, false), long);
        let _ = (t.say(&"Okay. ".repeat(39), false), t.say(&"a and ".repeat(600), false), t.order(&"पर ".repeat(60)));
    }

    #[test]
    fn a_broken_line_is_left_out() {
        let (lines, broken) = read("\u{FEFF}lost => x\n[says]\n\n# => no\nno arrow\n => nothing\nOkay. => a\r\n# [names]\n[orders]\nstop => b | c |");
        assert_eq!(broken, ["lost => x", "no arrow", "=> nothing"]);
        assert_eq!(lines.iter().map(|l| (l.section, l.left, l.right)).collect::<Vec<_>>(), [(Section::Says, "Okay.", "a"), (Section::Orders, "stop", "b | c |")]);
        for bad in ["{", "a } b", "{x}", "{*x}", "{300}"] {
            assert_eq!(pieces(bad, true), None, "{bad}");
        }
        assert_eq!(pieces("{a|b}{}{}{3}{*}", false).map(|p| (p.len(), slots(&p))), Some((5, vec![(Kind::Part, 1), (Kind::Part, 2), (Kind::Part, 3), (Kind::Words, 1)])));
        let _ = Table::new(Tongue::French, "[says]\n{ => }\nA {} => {\n[orders]\n} => {\nx => ... | {}\n[numbers]\nten => dix\n[fillers]\nx => , | .").order("x, .");
    }

    /// How many bytes the words and spaces have together.
    fn sum(all: &[Sound]) -> usize {
        all.iter().map(|s| s.text.len() + usize::from(s.whitespace)).sum()
    }

    #[test]
    fn a_text_is_cut_into_words_and_marks() {
        let cut = |t: &str| split(t).iter().map(|s| s.text.clone() + if s.whitespace { "_" } else { "" }).collect::<Vec<_>>().join("|");
        for (text, parts) in [
            ("ਮੈਂ ਸੁਣ ਰਹੀ ਹਾਂ।", "ਮੈਂ_|ਸੁਣ_|ਰਹੀ_|ਹਾਂ|।"),
            ("ਹਾਂ, ਕੀ?! \u{201C}ਠੀਕ।\u{201D} (3.5) 4:30", "ਹਾਂ|,_|ਕੀ|?!_|\u{201C}|ਠੀਕ|।|\u{201D}_|(|3.5|)_|4:30"),
            ("l'eau... d'accord!", "l'eau|..._|d'accord|!"),
            ("a  b \u{A0}c", "a_|_|b_|\u{A0}|c"),
            ("example.com - 50%", "example.com_|-_|50%"),
            ("", ""),
            (" ", "_"),
        ] {
            assert_eq!(cut(text), parts, "{text}");
            let all = split(text);
            assert_eq!(sum(&all), text.len(), "{text}");
            let mut at = 0;
            for s in all {
                assert_eq!(&text[at..at + s.text.len()], s.text);
                at += s.text.len() + usize::from(s.whitespace);
            }
        }
    }

    /// The new ones about her language and her person, which others have added.
    const NEW: &[&str] = &["speak english", "speak hindi", "speak punjabi", "speak spanish", "speak french", "use the man's voice", "use the woman's voice", "use the kid's voice", "be professional", "be sarcastic", "be unhinged",
        "be a butler", "be hype", "be normal", "hello", "thank you"];

    /// True if this needs no AI.
    fn is_clear(order: &str) -> bool {
        let steers = [steer::means_stop, steer::objects, steer::waits, steer::goes_on, steer::agrees, steer::allows, steer::refuses];
        let mut all = apps::pretend(apps::MANY);
        all.extend(apps::pretend(&["WhatsApp"]));
        let plan = local::plan(order, &all);
        steers.iter().any(|f| f(order)) || stencils::find(order).is_some() || chat::own(order).is_some() || (!plan.steps.is_empty() && plan.rest.is_empty())
    }

    #[test]
    fn every_order_of_the_list_works() {
        let (lines, broken) = read(ENGLISH);
        assert!(broken.is_empty(), "{broken:?}");
        let mut bad = Vec::new();
        let mut many = 0;
        for l in lines.iter().filter(|l| l.section == Section::Orders && !NEW.contains(&l.left)) {
            many += 1;
            let name = if l.left.starts_with("draw") { "a house" } else if l.left.starts_with("search") { "YouTube" } else { "Calculator" };
            let order = l.left.replace("{}", name).replace("{*}", "green tea").replace("{n}", "3");
            if !is_clear(&order) {
                bad.push(order);
            }
        }
        for l in lines.iter().filter(|l| l.section == Section::Names && !PEOPLE.contains(&l.left.to_lowercase().as_str())) {
            let drawn = ["a ", "an ", "the "].iter().any(|a| l.left.starts_with(a));
            let order = format!("{} {}", if drawn { "draw" } else { "open" }, l.left);
            if !is_clear(&order) {
                bad.push(order);
            }
        }
        assert!(bad.is_empty() && many > 100, "{bad:#?}");
    }

    /// A language in which everything is known: each line in arrows.
    fn arrows() -> Table {
        let mut now = String::new();
        for l in ENGLISH.lines() {
            now += &match l.strip_suffix(" =>") {
                Some(left) if !l.starts_with('#') => format!("{left} => \u{2192}{left}\n"),
                _ => format!("{l}\n"),
            };
        }
        Table::new(Tongue::Hindi, &now)
    }

    #[test]
    fn all_that_she_says_is_in_the_list() {
        let t = arrows();
        let mut said: Vec<String> = [
            "Okay. I speak Punjabi now.", "Okay, Jarvis here.", "Okay, Henry here.", "Hello, I'm Jarvis.", "Hello, I'm Henry.", "Hello, I'm Jarvis. I'm listening.", "I can't hear you: the microphone is muted. But you can click me and type.",
            "Good morning. I'm Autumn. I'm listening.", "Good morning. It's eight forty-six in the morning. The battery is down to 12 percent.", "I think with Claude Haiku 4.5, with high effort.",
            "Okay. From now on, I think with Qwen3 4B on this PC.", "For OpenAI I need a key first. You can put it in here.", "Opened Paint.", "Opened the YouTube results for \"lo-fi. No ads\" in Chrome.",
            "Opening a new tab", "Pressing Ctrl+Z 3 times in the browser", "Clicking \u{201C}Sign in. Now\u{201D}", "Minimize: this window", "Search YouTube for \"cats\" in a new tab", "Set the volume to 40 percent",
            "Run \"del C:\\x\\*\" in Windows PowerShell", "Open setup.exe (this may run a program)", "Press Delete in this window on \"old. txt\" (deletes the selection)", "Click button \"Send\", in a new tab behind this one",
            "Give the web page the file \"C:\\Users\\x\\taxes.pdf\"\nClick button \"Open\"", "Only Chrome is open.", "Paint, Chrome and 2 more are open.", "Reminder in 10 minutes: call mum.", "A reminder: call mum. It was due at noon.",
            "Your ten-minute timer is done.", "Your timer for 1 hour and 5 minutes is done. (4:30 pm)", "I could not open it: Windows could not open foo.", "I tried it 3 times, but it didn't work.", "Drew a hut and a tree.",
            "There was only room for 2 of 5.", "I could not start Qwen3 4B: there is not enough memory for this model.", "Your AI server isn't running, so I've started Qwen3 4B myself. Something else is using your graphics card, so I think more slowly for now.",
            "Make the roof red", "Waking up Qwen3 4B\u{2026}", "Please click Allow or Don\u{2019}t.", "Use the file \"C:\\a. B.exe\" (this kind of file runs as a program)", "You have 2 monitors.", "Yes, I can see all 3 of your screens.",
            "Opened 2 new tabs: \u{201C}One\u{201D}, \u{201C}Two\u{201D}.", "Clicked \u{201C}One. Two\u{201D}.", "Opening the Bluetooth settings.", "I think with GPT-6.2 Sol from OpenAI on your ChatGPT plan, with low effort.", "For ChatGPT, please sign in here. A key works, too.", "Manage usage", "Windows could not open your browser.",
        ].map(String::from).to_vec();
        for hour in 0..24 {
            said.extend([0, 5, 12, 46].map(|m| format!("It's {}.", pc::clock(hour, m))));
        }
        // Each day of a month, and whatever today is.
        said.extend((0..40).map(|d| format!("You had an alarm {}, but I could not ring then.", pc::when(1_798_600_000 + d * 86_400, 1_798_500_000))));
        use Why::*;
        for company in Company::ALL {
            said.extend([Nobody, NoKey, Key, Credit, Limit, Plan, Slow, Busy, Model, Address, Keeps, Blind, Region, Denied, Blocked, Long, Away, Broken, Memory, Disk, Field, Other].map(|k| Trouble::new(company, k, "").to_string()));
        }
        let missing: Vec<_> = said.iter().filter(|s| t.translate(s, true).is_none_or(|out| !out.starts_with('\u{2192}'))).collect();
        assert!(missing.is_empty(), "{missing:#?}");
        // The parts have been found as well.
        for (english, all) in [
            ("It's Sunday, the 27th of December.", "→It's →→Sunday, the 27th of →December."),
            ("It's seven oh five in the evening.", "→It's →→7 oh →5 in the evening."),
            ("You had an alarm on Friday, the 1st of January, at noon, but I could not ring then.", "→You had an alarm →on →Friday, the 1st of →January, at →noon, but I could not ring then."),
            ("Your ten-minute timer is done.", "→Your →→10-minute timer is done."),
            ("I'm Autumn.", "→I'm Autumn."),
            ("I think with gpt-5 from OpenAI, with high effort.", "→I think with →→gpt-5 from OpenAI, with →high effort."),
            ("Opening Paint in a new window in Chrome", "→Opening →→Paint in a new window in →Chrome"),
        ] {
            assert_eq!(t.say(english, true), all, "{english}");
        }
    }

    #[test]
    fn it_is_quick() {
        let t = arrows();
        let start = std::time::Instant::now();
        for i in 0..200 {
            // New texts, which nobody remembers.
            let _ = (t.say(&format!("The weather {i} is nice and cold today, with some rain in the evening."), true), t.order(&format!("what do you think about number {i} and all of the others there")));
        }
        assert!(start.elapsed().as_millis() < 2000, "{:?}", start.elapsed());
    }

    #[test]
    fn the_list_is_in_order() {
        let (lines, broken) = read(ENGLISH);
        assert!(broken.is_empty(), "{broken:?}");
        let mut seen = HashSet::new();
        for l in &lines {
            assert!(l.right.is_empty() && seen.insert((l.section, l.left)), "{}", l.left);
            assert!(pieces(l.left, true).is_some(), "{}", l.left);
        }
    }

    #[test]
    fn every_language_fits_the_list() {
        let (list, _) = read(ENGLISH);
        let known: HashSet<_> = list.iter().map(|l| (l.section, l.left)).collect();
        let mut wrong = Vec::new();
        for (name, text) in FILES {
            let (lines, broken) = read(text);
            wrong.extend(broken.iter().map(|l| format!("{name}: this is no line: {l}")));
            let (mut seen, mut ways_of, mut names) = (HashSet::new(), HashMap::new(), HashMap::new());
            for l in &lines {
                let mut bad = |what: &str| wrong.push(format!("{name}: {what}: {} => {}", l.left, l.right));
                if !matches!(l.section, Section::Numbers | Section::Fillers) && !known.contains(&(l.section, l.left)) {
                    bad("this is not in english.txt");
                }
                if l.section == Section::Numbers && l.left.parse::<u32>().is_err() {
                    bad("this is no number");
                }
                if !seen.insert((l.section, l.left)) {
                    bad("this is there twice");
                }
                if l.right.is_empty() {
                    continue;
                }
                let left = pieces(l.left, true).map(|p| slots(&p));
                let all: Vec<&str> = if l.section == Section::Says { vec![l.right] } else { ways(l.right).collect() };
                for way in all {
                    let (his, hers) = (pieces(way, true).map(|p| slots(&p)), pieces(way, false).map(|p| slots(&p)));
                    if his != left || hers != left {
                        bad("the brackets are not the same");
                    }
                    let same = |s: &str| pieces(s, true).unwrap_or_default().iter().map(|p| match p {
                        Piece::Text(t) => plain(t),
                        Piece::Slot(s) => format!("{s:?}"),
                    }).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
                    // "“{*}”" has none in English either.
                    if plain(way).is_empty() && !plain(l.left).is_empty() {
                        bad("this has no words");
                    }
                    let other = match l.section {
                        Section::Orders => ways_of.insert(same(way), l.left),
                        Section::Names => names.insert(same(way), l.left),
                        _ => None,
                    };
                    if let Some(other) = other.filter(|o| *o != l.left) {
                        bad(&format!("\"{way}\" is also \"{other}\""));
                    }
                }
            }
            let done: HashSet<_> = lines.iter().filter(|l| !l.right.is_empty()).map(|l| (l.section, l.left)).collect();
            let missing: Vec<_> = list.iter().filter(|l| l.section != Section::Fillers && !done.contains(&(l.section, l.left))).map(|l| l.left).collect();
            wrong.extend(missing.iter().map(|l| format!("{name}: this is missing: {l}")));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The languages with some words of theirs, which are in no order and no name.
    const WORDS_OF: [(Tongue, &str); 4] = [(Tongue::Hindi, "हरी चाय"), (Tongue::Punjabi, "ਹਰੀ ਚਾਹ"), (Tongue::Spanish, "zapatos rojos"), (Tongue::French, "chaussures rouges")];

    #[test]
    fn every_way_to_say_it_leads_to_its_order() {
        let mut wrong = Vec::new();
        for ((t, words), (_, text)) in WORDS_OF.into_iter().zip(FILES) {
            let lines = read(text).0;
            let first = |name: &str| lines.iter().find(|l| l.section == Section::Names && l.left == name).and_then(|l| ways(l.right).next()).unwrap_or_default();
            for l in lines.iter().filter(|l| l.section == Section::Orders) {
                let name = if l.left.starts_with("draw") { "a house" } else if l.left.starts_with("search") { "YouTube" } else { "Calculator" };
                let english = l.left.replace("{}", name).replace("{*}", words).replace("{n}", "3");
                for way in ways(l.right) {
                    let said = way.replace("{}", first(name)).replace("{*}", words).replace("{n}", "3");
                    // "को बंद करो" needs her name before it.
                    let mut got = from(t, &said).unwrap_or_default();
                    if got.is_empty() && ["को ", "ਨੂੰ "].iter().any(|p| said.starts_with(p)) {
                        got = from(t, &format!("{} {said}", first("Autumn"))).unwrap_or_default().replace("Autumn, ", "");
                    }
                    if got != english {
                        wrong.push(format!("{}: {said} => {got}, not {english}", t.name()));
                    }
                }
            }
            for l in lines.iter().filter(|l| l.section == Section::Names && !PEOPLE.contains(&l.left.to_lowercase().as_str())) {
                let shape = if ["a ", "an ", "the "].iter().any(|a| l.left.starts_with(a)) { "draw {}" } else { "open {}" };
                let order = lines.iter().find(|o| o.left == shape).and_then(|o| ways(o.right).next()).unwrap_or_default();
                for way in ways(l.right) {
                    let (said, english) = (order.replace("{}", way), shape.replace("{}", l.left));
                    let got = from(t, &said).unwrap_or_default();
                    if got != english {
                        wrong.push(format!("{}: {said} => {got}, not {english}", t.name()));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// What she says on a usual day.
    const ANSWERS: &[&str] = &[
        "It's eight forty-six in the morning.",
        "It's one o'clock in the afternoon.",
        "It's twelve oh five at night.",
        "It's Sunday, the 27th of December.",
        "Opened Calculator.",
        "Opened Calculator, Paint and YouTube.",
        "Opened the YouTube results for \"lo-fi\" in Chrome.",
        "Opened 2 new tabs: YouTube, Gmail.",
        "Timer: 5 minutes.",
        "Timer: 1 hour and 5 minutes.",
        "Your ten-minute timer is done.",
        "Your one-minute timer is done.",
        "Your timer for 1 hour and 5 minutes is done.",
        "Alarm: tomorrow at seven thirty in the morning.",
        "You had an alarm on Friday, the 1st of January, at noon, but I could not ring then.",
        "Good morning. It's eight o'clock in the morning. The battery is down to 12 percent.",
        "90 percent, and it's charging.",
        "Paint, Chrome and 2 more are open.",
        "Yes, I can see all 3 of your screens.",
        "I tried it 3 times, but it didn't work.",
        "I could not open it: Calculator is not open.",
        "I could not open it: Calculator did not show a window within 10 seconds.",
        "For OpenAI I need a key first. You can put it in here.",
        "Google Gemini is too busy right now. Please try again in a moment.",
        "Okay. From now on, I think with Qwen3 4B on this PC.",
        "I think with gpt-5 from OpenAI, with high effort.",
        "Close: this window",
        "Set the volume to 40 percent",
        "Press Delete in this window on \"old.txt\" (deletes the selection)",
        "Drew a hut and a tree.",
        "Opened the Bluetooth settings.",
        "Your AI server isn't running, so I've started Qwen3 4B myself. Something else is using your graphics card, so I think more slowly for now.",
    ];

    #[test]
    fn typical_answers_are_whole_sentences() {
        /// Names stay as they are, and so do keys and models.
        const NAMES: &[&str] = &["paint", "youtube", "chrome", "gmail", "lo", "fi", "openai", "gemini", "google", "qwen3", "4b", "gpt", "5", "delete", "old", "txt", "bluetooth", "ai", "api", "key"];
        /// These are Spanish or French words as well.
        const SAME: &[&str] = &["selection", "moment", "minute", "minutes", "effort", "volume", "on", "a", "me", "no", "pc", "six"];
        for (t, _) in WORDS_OF {
            for english in ANSWERS {
                for man in [false, true] {
                    let out = to(t, english, man);
                    assert_ne!(out, *english, "{}", t.name());
                    let words: HashSet<String> = tokens(english).into_iter().map(|w| w.word).filter(|w| !w.bytes().all(|b| b.is_ascii_digit())).collect();
                    let left: Vec<_> = tokens(&out).into_iter().map(|w| w.word).filter(|w| words.contains(w) && !NAMES.contains(&w.as_str()) && !SAME.contains(&w.as_str())).collect();
                    assert!(left.is_empty() && !out.contains(['{', '}']), "{}: {english} => {out}: {left:?}", t.name());
                    let latin = tokens(&out).into_iter().map(|w| w.word).find(|w| w.bytes().any(|b| b.is_ascii_alphabetic()) && !NAMES.contains(&w.as_str()));
                    assert!(latin.is_none() || matches!(t, Tongue::Spanish | Tongue::French), "{}: {english} => {out}: {latin:?}", t.name());
                }
            }
        }
        for (t, english, out) in [
            (Tongue::Spanish, "It's one o'clock in the afternoon.", "Es la una de la tarde."),
            (Tongue::Spanish, "It's one oh five in the morning.", "Es la una y cinco de la mañana."),
            (Tongue::Spanish, "It's twelve forty-six in the morning.", "Son las doce y cuarenta y seis de la noche."),
            (Tongue::Spanish, "Your one-minute timer is done.", "Tu temporizador de un minuto terminó."),
            (Tongue::Spanish, "Your one-hour timer is done.", "Tu temporizador de una hora terminó."),
            (Tongue::Spanish, "Your twenty-one-minute timer is done.", "Tu temporizador de veintiún minutos terminó."),
            (Tongue::Spanish, "Your thirty-one-minute timer is done.", "Tu temporizador de treinta y un minutos terminó."),
            (Tongue::French, "It's one o'clock in the afternoon.", "Il est une heure de l'après-midi."),
            (Tongue::French, "It's twelve oh five in the morning.", "Il est minuit cinq."),
            (Tongue::French, "It's twelve thirty in the afternoon.", "Il est midi trente."),
            (Tongue::French, "Your one-minute timer is done.", "Votre minuteur d'une minute est terminé."),
            (Tongue::French, "It's Friday, the 1st of January.", "Nous sommes le vendredi 1er janvier."),
            (Tongue::French, "It's Thursday, the 21st of January.", "Nous sommes le jeudi 21 janvier."),
            (Tongue::Hindi, "It's twelve forty-six in the morning.", "जी, रात के बारह बजकर छियालीस मिनट।"),
            (Tongue::Punjabi, "It's twelve forty-six in the morning.", "ਰਾਤ ਦੇ ਬਾਰਾਂ ਵੱਜ ਕੇ ਛਿਆਲੀ ਮਿੰਟ।"),
            (Tongue::Punjabi, "Opened the Bluetooth settings.", "ਬਲੂਟੁੱਥ ਦੀਆਂ ਸੈਟਿੰਗਾਂ ਖੋਲ੍ਹ ਦਿੱਤੀਆਂ।"),
            (Tongue::Punjabi, "Opened a new tab in Chrome.", "ਕ੍ਰੋਮ ਵਿੱਚ ਨਵੀਂ ਟੈਬ ਖੋਲ੍ਹ ਦਿੱਤੀ।"),
            (Tongue::Punjabi, "Opened Calculator.", "ਕੈਲਕੁਲੇਟਰ ਖੋਲ੍ਹ ਦਿੱਤਾ।"),
        ] {
            assert_eq!(to(t, english, false), out, "{english}");
        }
    }

    #[test]
    fn typical_orders_are_understood() {
        let all: [(Tongue, &[(&str, &str)]); 4] = [
            (Tongue::Hindi, &[
                ("यूट्यूब खोलो", "open YouTube"),
                ("ऑटम, प्लीज़ कैलकुलेटर खोल दो।", "Autumn, open Calculator"),
                ("अरे ऑटम, क्रोम बंद कर दो", "Autumn, close Chrome"),
                ("पाँच मिनट का टाइमर लगाओ", "set a timer for 5 minutes"),
                ("मेरे लिए पच्चीस मिनट का टाइमर लगाओ प्लीज़", "set a timer for 25 minutes"),
                ("यूट्यूब पर अरिजीत सिंह के गाने चलाओ", "play अरिजीत सिंह के गाने on YouTube"),
                ("दिल्ली का मौसम सर्च करो", "search for दिल्ली का मौसम"),
                ("गूगल मैप्स पर इंडिया गेट सर्च करो", "search Google Maps for इंडिया गेट"),
                ("कितने बजे हैं?", "what time is it"),
                ("जार्विस, रुको!", "Autumn, stop"),
                ("हाँ, कर दो", "do it"),
                ("नहीं", "no"),
                ("ज़रा वॉल्यूम बढ़ाओ", "volume up"),
                ("नीचे स्क्रॉल करो", "scroll down"),
                ("यह विंडो बंद करो", "close this window"),
                ("ऑटम को बंद करो", "Autumn, close yourself"),
                ("टाइप करो मैं घर पहुँच गया, धन्यवाद", "type मैं घर पहुँच गया, धन्यवाद"),
                ("एक घर बनाओ", "draw a house"),
            ]),
            (Tongue::Punjabi, &[
                ("ਯੂਟਿਊਬ ਖੋਲ੍ਹੋ", "open YouTube"),
                ("ਔਟਮ, ਕਿਰਪਾ ਕਰਕੇ ਕੈਲਕੁਲੇਟਰ ਖੋਲ੍ਹੋ।", "Autumn, open Calculator"),
                ("ਕ੍ਰੋਮ ਬੰਦ ਕਰੋ", "close Chrome"),
                ("ਪੰਜ ਮਿੰਟ ਦਾ ਟਾਈਮਰ ਲਾਓ", "set a timer for 5 minutes"),
                ("ਮੇਰੇ ਲਈ 25 ਮਿੰਟ ਦਾ ਟਾਈਮਰ ਲਗਾਓ ਪਲੀਜ਼", "set a timer for 25 minutes"),
                ("ਯੂਟਿਊਬ 'ਤੇ ਦਿਲਜੀਤ ਦੇ ਗਾਣੇ ਚਲਾਓ", "play ਦਿਲਜੀਤ ਦੇ ਗਾਣੇ on YouTube"),
                ("ਅੰਮ੍ਰਿਤਸਰ ਦਾ ਮੌਸਮ ਸਰਚ ਕਰੋ", "search for ਅੰਮ੍ਰਿਤਸਰ ਦਾ ਮੌਸਮ"),
                ("ਕਿੰਨੇ ਵਜੇ ਹਨ?", "what time is it"),
                ("ਜਾਰਵਿਸ, ਰੁਕੋ!", "Autumn, stop"),
                ("ਹਾਂ ਕਰ ਦਿਓ", "do it"),
                ("ਨਹੀਂ ਜੀ", "no"),
                ("ਜ਼ਰਾ ਆਵਾਜ਼ ਵਧਾਓ", "make it louder"),
                ("ਥੱਲੇ ਸਕ੍ਰੋਲ ਕਰੋ", "scroll down"),
                ("ਔਟਮ ਨੂੰ ਬੰਦ ਕਰੋ", "Autumn, close yourself"),
                ("ਟਾਈਪ ਕਰੋ ਤੁਹਾਡੀ ਮਦਦ ਲਈ ਧੰਨਵਾਦ", "type ਤੁਹਾਡੀ ਮਦਦ ਲਈ ਧੰਨਵਾਦ"),
                ("ਇੱਕ ਘਰ ਬਣਾਓ", "draw a house"),
            ]),
            (Tongue::Spanish, &[
                ("Abre YouTube", "open YouTube"),
                ("Autumn, por favor abre la calculadora.", "Autumn, open Calculator"),
                ("Oye Autumn, ¿puedes cerrar Chrome?", "Autumn, close Chrome"),
                ("Pon un temporizador de cinco minutos", "set a timer for 5 minutes"),
                ("Ponme un temporizador de 25 minutos, porfa", "set a timer for 25 minutes"),
                ("Pon canciones de Shakira en YouTube", "play canciones de Shakira on YouTube"),
                ("Busca recetas de pan de maíz, por favor", "search for recetas de pan de maíz"),
                ("Busca el Zócalo en Google Maps", "search Google Maps for el Zócalo"),
                ("¿Qué hora es?", "what time is it"),
                ("¡Jarvis, para!", "Autumn, stop"),
                ("Sí, hazlo", "do it"),
                ("No.", "no"),
                ("Súbele al volumen", "volume up"),
                ("Un poco más abajo", "scroll down a little"),
                ("Cierra esta ventana", "close this window"),
                ("Recuérdame en diez minutos que tengo que llamar a mi mamá", "remind me in 10 minutes to llamar a mi mamá"),
                ("Escribe lo siguiente: te veo ahora, gracias", "type te veo ahora, gracias"),
                ("Dibújame una casa", "draw a house"),
            ]),
            (Tongue::French, &[
                ("Ouvre YouTube", "open YouTube"),
                ("Autumn, ouvre la calculatrice, s'il te plaît.", "Autumn, open Calculator"),
                ("Hé Autumn, tu peux fermer Chrome ?", "Autumn, close Chrome"),
                ("Mets un minuteur de cinq minutes", "set a timer for 5 minutes"),
                ("Mets un minuteur de vingt-cinq minutes s'il vous plaît", "set a timer for 25 minutes"),
                ("Mets une chanson de Stromae sur YouTube", "play une chanson de Stromae on YouTube"),
                ("Cherche une recette de crêpes s\u{2019}il te plaît", "search for une recette de crêpes"),
                ("Cherche la tour Eiffel sur Google Maps", "search Google Maps for la tour Eiffel"),
                ("Quelle heure est-il ?", "what time is it"),
                ("Jarvis, arrête !", "Autumn, stop"),
                ("Oui, vas-y", "go ahead"),
                ("Non merci", "no"),
                ("Monte le son", "make it louder"),
                ("Descends un peu", "scroll down a little"),
                ("Ferme cette fenêtre", "close this window"),
                ("Rappelle-moi dans dix minutes d'appeler maman", "remind me in 10 minutes to appeler maman"),
                ("Tape je suis en route, merci bien", "type je suis en route, merci bien"),
                ("Dessine-moi une maison", "draw a house"),
            ]),
        ];
        let mut wrong = Vec::new();
        for (t, orders) in all {
            assert!(orders.len() >= 12);
            for (said, english) in orders {
                let got = from(t, said).unwrap_or_default();
                if got != *english {
                    wrong.push(format!("{}: {said} => {got}, not {english}", t.name()));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_no_never_becomes_a_yes() {
        let all: [(Tongue, &[&str], &[&str]); 4] = [
            (Tongue::Hindi, &["नहीं", "नहीं, मत करो", "मत करो", "यह मत करो", "नहीं नहीं", "बिल्कुल नहीं", "अभी नहीं", "रहने दो", "ना", "ठीक है, रहने दो", "हाँ नहीं", "नहीं, ठीक है", "रुको, अभी मत करो", "ऐसा मत करना", "ok ok lekin mat bhejo", "ओके ओके, लेकिन मत भेजो"], &["हाँ", "जी हाँ", "हाँ, कर दो", "प्लीज़ कर दो"]),
            (Tongue::Punjabi, &["ਨਹੀਂ", "ਨਹੀਂ, ਨਾ ਕਰੋ", "ਨਾ ਕਰੋ", "ਇਹ ਨਾ ਕਰੋ", "ਬਿਲਕੁਲ ਨਹੀਂ", "ਅਜੇ ਨਹੀਂ", "ਰਹਿਣ ਦਿਓ", "ਨਾ ਜੀ", "ਹਾਂ ਨਹੀਂ", "ਚਲੋ ਰਹਿਣ ਦਿਓ", "ਨਾ ਕਰਿਓ", "ਹੁਣ ਨਾ ਕਰੋ", "ਓਕੇ ਓਕੇ, ਪਰ ਨਾ ਭੇਜੋ", "Ok ok, ਪਰ ਨਾ ਭੇਜੋ"], &["ਹਾਂ", "ਹਾਂ ਜੀ", "ਹਾਂ ਕਰ ਦਿਓ", "ਕਰ ਦਿਓ ਪਲੀਜ਼"]),
            (Tongue::Spanish, &["No", "No, no lo hagas", "No lo hagas", "Mejor no", "Ahora no", "No, gracias", "Claro que no", "Por supuesto que no", "No quiero", "Sí, no", "Bueno, no", "Vale, no", "Ni lo sueñes", "Déjalo", "No hagas eso ahora", "Ok, pero no lo hagas", "OK pero eso no", "Ok ok, pero no lo mandes", "Okay... ok, espera, todavía no lo mandes"], &["Sí", "Sí, claro", "Hazlo, por favor", "Adelante"]),
            (Tongue::French, &["Non", "Non, ne fais pas ça", "Ne le fais pas", "Ne fais pas ça", "Surtout pas", "Pas maintenant", "Non merci", "Oui mais non", "Laisse tomber", "N'y va pas", "Ok, non", "Pas du tout", "Bien sûr que non", "Vas-y pas", "Ok, mais ne fais pas ça", "Okay, attends, pas ça", "OK, OK, attends, pas encore", "Ok ok, mais n'envoie pas", "Ok-ok, mais pas ça", "OK...ok, non"], &["Oui", "Oui, vas-y", "Fais-le, s'il te plaît", "Allez-y"]),
        ];
        for (t, noes, yeses) in all {
            // The name before it changes nothing.
            for s in noes.iter().flat_map(|s| [s.to_string(), format!("Autumn, {s}")]) {
                // What is no order is looked at as it is, and it can begin with "ok".
                let order = crate::tongue::heard(t, &s);
                let order = order.trim_start_matches("Autumn, ");
                assert!(!steer::allows_in(t, order) && !steer::agrees(order), "{}: {s} => {order}", t.name());
            }
            for s in yeses {
                let order = from(t, s).unwrap_or_default();
                assert!(steer::allows_in(t, &order) || steer::agrees(&order), "{}: {s} => {order}", t.name());
            }
        }
    }

    #[test]
    fn a_stop_stops_whatever_stands_beside_it() {
        let all: [(Tongue, &[&str]); 4] = [
            (Tongue::French, &["Non, arrête !", "Mais arrête !", "Arrête, arrête, s'il te plaît", "Arrête maintenant", "Arrête tout de suite", "Stop tout", "Non non, arrête ça tout de suite", "J'ai dit stop !", "Je t'ai dit d'arrêter", "Attends, stop", "Oui, arrête", "Arrête, Autumn, arrête !", "Arrête de taper", "Non, arrête de cliquer", "Ça suffit !"]),
            (Tongue::Spanish, &["Para, para, por favor", "No, para", "Detente ya", "Espera, espera, para", "¡Ya, para ya!", "Pero para, hombre", "Te dije que pares", "Sí, para", "¡Para todo ya!", "Deja de escribir", "Para de dibujar, por favor", "¡Quieto!"]),
            (Tongue::Hindi, &["नहीं, रुको!", "अरे रुको रुको", "ऑटम रुको रुको प्लीज़", "रुको यार", "रुको ना", "मैंने कहा रुको", "बस करो यार", "अभी रुको", "नहीं नहीं रुको", "रूको, रूको", "लिखना बंद करो यार", "काम रोक दो"]),
            (Tongue::Punjabi, &["ਨਹੀਂ, ਰੁਕੋ", "ਓਏ ਰੁਕੋ ਰੁਕੋ", "ਰੁਕੋ ਯਾਰ", "ਨਾ, ਰੁਕੋ", "ਬੱਸ ਕਰੋ ਯਾਰ", "ਮੈਂ ਕਿਹਾ ਰੁਕੋ", "ਰੁਕੋ ਨਾ", "ਨਾ ਨਾ ਰੁਕੋ", "ਕੰਮ ਰੋਕ ਦਿਓ"]),
        ];
        for (t, s) in all.iter().flat_map(|(t, all)| all.iter().map(|s| (*t, *s))) {
            let got = crate::tongue::heard(t, s);
            assert!(steer::means_stop(&got) && got.trim_start_matches("Autumn, ") == "stop", "{s} => {got}");
        }
        for (t, said, order) in [
            (Tongue::French, "Non, attends", "no, wait"), (Tongue::French, "Attends, attends un peu", "wait"), (Tongue::French, "Non, annule", "cancel"), (Tongue::French, "Mais non !", "no"),
            (Tongue::Spanish, "No, espera", "no, wait"), (Tongue::Spanish, "No, no, ahora no", "no"), (Tongue::Hindi, "नहीं यार", "no"), (Tongue::Hindi, "मत करो", "no"), (Tongue::Punjabi, "ਨਹੀਂ ਯਾਰ", "no"),
            (Tongue::French, "Arrête la musique", "stop the music"),
        ] {
            assert_eq!(from(t, said).as_deref(), Some(order), "{said}");
        }
        // One word more is something else, and some say the opposite.
        for (t, said) in [
            (Tongue::French, "N'arrête pas"), (Tongue::French, "Non, arrête la musique et ouvre Paint"), (Tongue::French, "Arrête, la musique est trop forte"), (Tongue::French, "Oui, non"), (Tongue::French, "Non, maintenant"),
            (Tongue::Spanish, "No, para mañana"), (Tongue::Spanish, "No pares"), (Tongue::Spanish, "No quiero parar"), (Tongue::Spanish, "No, ahí"), (Tongue::Spanish, "Para el viernes"),
            (Tongue::Hindi, "मत रुको"), (Tongue::Hindi, "रुको मत"), (Tongue::Hindi, "हाँ नहीं"), (Tongue::Punjabi, "ਨਾ ਰੁਕੋ"), (Tongue::Punjabi, "ਬੱਸ ਕਿੱਥੇ ਰੁਕਦੀ ਹੈ"),
        ] {
            assert_eq!(from(t, said), None, "{said}");
        }
    }

    #[test]
    fn a_second_order_is_not_typed() {
        for (t, said) in [
            (Tongue::French, "Tape bonjour et appuie sur entrée"), (Tongue::French, "Tape bonjour et valide"), (Tongue::French, "Tape bonjour, appuie sur entrée"), (Tongue::French, "Cherche des chats et clique sur le premier résultat"), (Tongue::French, "Tape bonjour dans Word"), (Tongue::French, "Tape bonjour à Marie dans WhatsApp"),
            (Tongue::Spanish, "Teclea hola y presiona Enter"), (Tongue::Spanish, "Teclea hola y pulsa Enter"), (Tongue::Spanish, "Teclea hola y dale a Enter"), (Tongue::Spanish, "Teclea hola y borra lo demás"), (Tongue::Spanish, "Busca gatos y pulsa el primero"),
            (Tongue::Spanish, "Teclea hola en el bloc de notas"),
            (Tongue::Hindi, "टाइप करो हेलो और एंटर दबाओ"), (Tongue::Hindi, "टाइप करो हेलो और भेज दो"), (Tongue::Hindi, "टाइप करो नोटपैड में हेलो"),
            (Tongue::Punjabi, "ਟਾਈਪ ਕਰੋ ਹੈਲੋ ਤੇ ਐਂਟਰ ਦਬਾਓ"), (Tongue::Punjabi, "ਨੋਟਪੈਡ ਖੋਲ੍ਹ ਕੇ ਹੈਲੋ ਟਾਈਪ ਕਰੋ"), (Tongue::Punjabi, "ਵਰਡ ਵਿੱਚ ਮੇਰਾ ਨਾਮ ਟਾਈਪ ਕਰੋ"),
        ] {
            assert_eq!(from(t, said), None, "{said}");
        }
        for (t, said, order) in [
            (Tongue::French, "Tape bonjour et merci", "type bonjour et merci"), (Tongue::French, "Cherche du pain et du beurre", "search for du pain et du beurre"), (Tongue::Spanish, "Teclea hola y buenos días", "type hola y buenos días"),
            (Tongue::Hindi, "टाइप करो राम और श्याम आ रहे हैं", "type राम और श्याम आ रहे हैं"), (Tongue::Hindi, "10 मिनट बाद याद दिलाना कि दूध और ब्रेड लाओ", "remind me in 10 minutes to दूध और ब्रेड लाओ"),
            (Tongue::Punjabi, "ਟਾਈਪ ਕਰੋ ਮੈਂ ਘਰ ਤੇ ਹਾਂ", "type ਮੈਂ ਘਰ ਤੇ ਹਾਂ"),
        ] {
            assert_eq!(from(t, said).as_deref(), Some(order), "{said}");
        }
    }

    #[test]
    fn what_only_looks_like_an_order_is_left_to_the_ai() {
        let all: [(Tongue, &[&str]); 4] = [
            (Tongue::Spanish, &[
                // Half an hour too early.
                "Recuérdame en 2 horas y media llamar a Ana", "Recuérdame en una hora y media llamar a Ana", "Recuérdame en 1 hora y 30 minutos llamar a Ana", "Recuérdame en 1 hora con 20 minutos sacar la basura",
                // A file is not on the web.
                "Busca la factura en el escritorio", "Busca la factura en el escritorio, por favor", "Busca mi contrato en Documentos", "Busca la factura en mi computadora", "Busca la palabra en Word", "Busca el archivo de la factura", "Busca en el escritorio la factura",
                "Cómo llegar a ser médico", "Cómo llego a fin de mes", "Cómo llegar a tiempo",
            ]),
            (Tongue::French, &["Cherche la facture sur le bureau", "Cherche les fichiers PDF sur mon bureau", "Cherche le fichier facture", "Cherche sur mon ordinateur la photo du chat", "Mets la vidéo précédente sur YouTube", "Cherche mon contrat dans les documents", "Comment aller à la ligne", "Comment je vais à la page suivante", "Mais la musique..."]),
            (Tongue::Hindi, &["डेस्कटॉप पर मेरी फ़ाइल सर्च करो", "डाउनलोड्स में बिल सर्च करो", "मेरी फ़ाइल सर्च करो", "इस एरर को ठीक करने का रास्ता बताओ", "पैसे कमाने का रास्ता बताओ"]),
            (Tongue::Punjabi, &["ਡੈਸਕਟਾਪ ਤੇ ਬਿੱਲ ਸਰਚ ਕਰੋ", "ਪੈਸੇ ਕਮਾਉਣ ਦਾ ਰਾਹ ਦੱਸੋ", "ਇਹ ਠੀਕ ਕਰਨ ਦਾ ਰਾਹ ਦੱਸੋ"]),
        ];
        for (t, s) in all.iter().flat_map(|(t, all)| all.iter().map(|s| (*t, *s))) {
            assert_eq!(from(t, s), None, "{s}");
        }
        for (t, said, order) in [
            (Tongue::Spanish, "Recuérdame en 2 horas llamar a Ana y a Luis", "remind me in 2 hours to llamar a Ana y a Luis"), (Tongue::Spanish, "Busca un escritorio blanco", "search for un escritorio blanco"),
            (Tongue::Spanish, "Busca vuelos en Google", "search Google for vuelos"), (Tongue::Spanish, "Cómo llego al mar", "give me directions to mar"), (Tongue::Spanish, "Cómo llegar a Madrid", "give me directions to Madrid"),
            (Tongue::French, "Cherche une lampe de bureau", "search for une lampe de bureau"), (Tongue::French, "Comment aller à la gare", "give me directions to la gare"),
            (Tongue::Hindi, "दिल्ली जाने का रास्ता बताओ", "give me directions to दिल्ली"), (Tongue::Hindi, "यूट्यूब पर बिल्ली सर्च करो", "search YouTube for बिल्ली"), (Tongue::Punjabi, "ਸਟੇਸ਼ਨ ਦਾ ਰਾਹ ਦੱਸੋ", "give me directions to ਸਟੇਸ਼ਨ"),
            // The player, and not a search for "en pause".
            (Tongue::French, "Mets en pause sur YouTube", "pause"), (Tongue::French, "Passe la pub sur YouTube", "skip ad"), (Tongue::French, "Sur YouTube, mets en pause", "pause"), (Tongue::French, "Mets le volume à 50 sur YouTube", "set the volume to 50"),
            (Tongue::Spanish, "Pon pausa en YouTube", "pause"), (Tongue::Spanish, "Pon el siguiente video en YouTube", "next video"), (Tongue::Spanish, "Pon el video en pantalla completa en YouTube", "full screen"),
            (Tongue::Hindi, "यूट्यूब पर अगला वीडियो चलाओ", "next video"), (Tongue::Hindi, "अगला वीडियो यूट्यूब पर चलाओ", "next video"), (Tongue::Punjabi, "ਯੂਟਿਊਬ ਤੇ ਅਗਲੀ ਵੀਡੀਓ ਚਲਾਓ", "next video"),
            (Tongue::French, "Mets Shakira sur YouTube", "play Shakira on YouTube"), (Tongue::Spanish, "Pon la música en YouTube", "play la música on YouTube"), (Tongue::Hindi, "यूट्यूब पर गाना चलाओ", "play गाना on YouTube"),
            (Tongue::French, "Mais en pause", "pause"), (Tongue::French, "Mets la musique", "play"),
        ] {
            assert_eq!(from(t, said).as_deref(), Some(order), "{said}");
        }
    }

    #[test]
    fn numbers_are_the_same_as_in_the_rest() {
        for text in (0..130).flat_map(|n| [pc::number(n), n.to_string(), pc::number(n).replace('-', " ")]).chain(["100%", "a hundred", "hundred", "", "x", " five "].map(String::from)) {
            assert_eq!(as_number(&text), pc::as_number(&text), "{text}");
        }
    }

    #[test]
    fn ordinary_sentences_are_no_orders() {
        let all: [(Tongue, &[&str]); 4] = [
            (Tongue::Hindi, &[
                "आज मौसम कैसा है", "कल मेरी मीटिंग कितने बजे है", "मुझे भूख लगी है", "भारत की राजधानी क्या है", "मैं कल दिल्ली जा रहा हूँ", "यूट्यूब पर वीडियो कैसे डालते हैं", "क्या तुम्हें क्रिकेट पसंद है",
                "मेरा लैपटॉप बहुत धीरे चल रहा है", "रुको मत, चलते रहो भाई", "दरवाज़ा बंद करो", "खिड़की खोलो और पंखा चलाओ", "यूट्यूब मत खोलो", "यह मत सर्च करो", "क्रोम और एज में क्या फ़र्क है", "मुझे एक चुटकुला सुनाओ",
                "मेरे बॉस को ईमेल लिखो कि मैं बीमार हूँ", "इस पेज का सारांश बताओ", "को बंद करो", "को सर्च करो", "टाइप करो एक कविता बारिश पर", "स्क्रीन पर बारिश पर एक कविता लिखो", "मेल खोलो और बिल की रसीद सर्च करो",
                "क्या कल बारिश होगी", "कैलकुलेटर क्या होता है", "हाँ लेकिन पहले मुझे बताओ क्यों", "नहीं पता मुझे", "मुझे नहीं लगता कि यह सही है", "पाँच मिनट पहले वह यहाँ था", "यह गाना बहुत अच्छा है", "मेरी बहन की शादी है",
                "यूट्यूब", "टाइमर कितना बचा है", "टाइप करो मेरा पासवर्ड",
            ]),
            (Tongue::Punjabi, &[
                "ਅੱਜ ਮੌਸਮ ਕਿਹੋ ਜਿਹਾ ਹੈ", "ਮੈਨੂੰ ਭੁੱਖ ਲੱਗੀ ਹੈ", "ਪੰਜਾਬ ਦੀ ਰਾਜਧਾਨੀ ਕੀ ਹੈ", "ਮੈਂ ਕੱਲ੍ਹ ਅੰਮ੍ਰਿਤਸਰ ਜਾ ਰਿਹਾ ਹਾਂ", "ਯੂਟਿਊਬ 'ਤੇ ਵੀਡੀਓ ਕਿਵੇਂ ਪਾਈਦੀ ਹੈ", "ਕੀ ਤੁਹਾਨੂੰ ਕ੍ਰਿਕਟ ਪਸੰਦ ਹੈ",
                "ਮੇਰਾ ਲੈਪਟਾਪ ਬਹੁਤ ਹੌਲੀ ਚੱਲ ਰਿਹਾ ਹੈ", "ਦਰਵਾਜ਼ਾ ਬੰਦ ਕਰੋ", "ਖਿੜਕੀ ਖੋਲ੍ਹੋ ਤੇ ਪੱਖਾ ਚਲਾਓ", "ਯੂਟਿਊਬ ਨਾ ਖੋਲ੍ਹੋ", "ਇਹ ਨਾ ਸਰਚ ਕਰੋ", "ਕ੍ਰੋਮ ਅਤੇ ਐੱਜ ਵਿੱਚ ਕੀ ਫ਼ਰਕ ਹੈ", "ਮੈਨੂੰ ਇੱਕ ਚੁਟਕਲਾ ਸੁਣਾਓ",
                "ਮੇਰੇ ਬੌਸ ਨੂੰ ਈਮੇਲ ਲਿਖੋ ਕਿ ਮੈਂ ਬਿਮਾਰ ਹਾਂ", "ਇਸ ਪੇਜ ਬਾਰੇ ਦੱਸੋ", "ਨੂੰ ਬੰਦ ਕਰੋ", "ਨੂੰ ਸਰਚ ਕਰੋ", "ਟਾਈਪ ਕਰੋ ਇੱਕ ਕਵਿਤਾ ਮੀਂਹ ਬਾਰੇ", "ਮੇਲ ਖੋਲ੍ਹੋ ਅਤੇ ਬਿੱਲ ਦੀ ਰਸੀਦ ਸਰਚ ਕਰੋ", "ਕੀ ਕੱਲ੍ਹ ਮੀਂਹ ਪਵੇਗਾ",
                "ਕੈਲਕੁਲੇਟਰ ਕੀ ਹੁੰਦਾ ਹੈ", "ਹਾਂ ਪਰ ਪਹਿਲਾਂ ਮੈਨੂੰ ਦੱਸੋ ਕਿਉਂ", "ਨਹੀਂ ਪਤਾ ਮੈਨੂੰ", "ਮੈਨੂੰ ਨਹੀਂ ਲੱਗਦਾ ਇਹ ਠੀਕ ਹੈ", "ਪੰਜ ਮਿੰਟ ਪਹਿਲਾਂ ਉਹ ਇੱਥੇ ਸੀ", "ਇਹ ਗਾਣਾ ਬਹੁਤ ਸੋਹਣਾ ਹੈ", "ਮੇਰੀ ਭੈਣ ਦਾ ਵਿਆਹ ਹੈ", "ਯੂਟਿਊਬ",
                "ਟਾਈਮਰ ਕਿੰਨਾ ਬਾਕੀ ਹੈ", "ਟਾਈਪ ਕਰੋ ਮੇਰਾ ਪਾਸਵਰਡ", "ਅੱਜ ਮੇਰਾ ਜਨਮ ਦਿਨ ਹੈ",
            ]),
            (Tongue::Spanish, &[
                "¿Qué tiempo hace hoy?", "Tengo hambre", "¿Cuál es la capital de Perú?", "Mañana me voy a Madrid", "¿Cómo subo un video a YouTube?", "¿Te gusta el fútbol?", "Mi laptop está muy lenta", "Para mi cumpleaños quiero un pastel",
                "Cierra la puerta de la cocina", "No abras YouTube", "No busques eso", "¿Qué diferencia hay entre Chrome y Edge?", "Cuéntame un chiste", "Escribe un correo a mi jefe diciendo que estoy enfermo", "Resume esta página",
                "Escribe un poema en la pantalla", "Teclea mi contraseña", "Busca vuelos a Lima y mándame los precios por correo", "Busca en Google una receta y luego ábrela", "¿Va a llover mañana?", "¿Qué es una calculadora?",
                "Sí, pero primero dime por qué", "No sé qué hacer", "No creo que eso sea correcto", "Hace cinco minutos estaba aquí", "Esa canción es muy buena", "Mi hermana se casa", "YouTube", "¿Cuánto le queda al temporizador?",
                "La música estaba muy alta anoche", "Abre YouTube y pon música tranquila", "Vale la pena ver esa película",
            ]),
            (Tongue::French, &[
                "Quel temps fait-il aujourd'hui ?", "J'ai faim", "Quelle est la capitale du Pérou ?", "Demain je pars à Lyon", "Comment mettre une vidéo sur YouTube ?", "Tu aimes le foot ?", "Mon ordinateur est très lent",
                "Ferme la porte de la cuisine", "N'ouvre pas YouTube", "Ne cherche pas ça", "Cherche pas", "Quelle est la différence entre Chrome et Edge ?", "Raconte-moi une blague", "Écris un mail à mon patron pour dire que je suis malade",
                "Résume cette page", "Écris un poème à l'écran", "Tape mon mot de passe", "Cherche des vols pour Rome et envoie-moi les prix", "Cherche une recette sur Google puis ouvre la première", "Est-ce qu'il va pleuvoir demain ?",
                "C'est quoi une calculatrice ?", "Oui mais dis-moi d'abord pourquoi", "Je ne sais pas quoi faire", "Je ne crois pas que ce soit juste", "Il y a cinq minutes il était là", "Cette chanson est très belle", "Ma sœur se marie",
                "YouTube", "Combien de temps reste-t-il au minuteur ?", "La musique était trop forte hier soir", "Ouvre YouTube et mets de la musique calme",
            ]),
        ];
        let mut wrong = Vec::new();
        for (t, said) in all {
            assert!(said.len() >= 30, "{} {}", t.name(), said.len());
            for s in said {
                if let Some(order) = from(t, s) {
                    wrong.push(format!("{}: {s} => {order}", t.name()));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn it_takes_no_time() {
        // The files are read before.
        for (t, _) in WORDS_OF {
            let _ = (to(t, "Okay.", true), from(t, "stop"));
        }
        // The average of a call. The best of some rounds counts, because other programs disturb it.
        let time = |f: &dyn Fn(usize) -> usize| (0..15).map(|i| { let (start, n) = (std::time::Instant::now(), f(i)); start.elapsed().as_nanos() as f64 / 1000.0 / n as f64 }).fold(f64::MAX, f64::min);
        let mut took = Vec::new();
        for ((t, words), (_, file)) in WORDS_OF.into_iter().zip(FILES) {
            let lines = read(file).0;
            let said: Vec<String> = lines.iter().filter(|l| l.section == Section::Orders).flat_map(|l| ways(l.right).take(3)).map(|w| w.replace("{*}", words).replace("{n}", "3")).collect();
            let to = time(&|i| {
                // Without the memory for what was asked before, as for a new text.
                ANSWERS.iter().for_each(|a| _ = std::hint::black_box(table(t).and_then(|t| t.translate(a, i % 2 == 0))));
                ANSWERS.len()
            });
            let from = time(&|_| {
                said.iter().for_each(|s| _ = std::hint::black_box(from(t, s)));
                said.len()
            });
            took.push((t, to, from));
        }
        println!("microseconds for to and from: {took:?}");
        assert!(took.iter().all(|t| cfg!(debug_assertions) || (t.1 < 50.0 && t.2 < 50.0)), "{took:?}");
    }

    #[test]
    fn hears_greetings_and_words_that_sound_alike() {
        for (t, said, order) in [
            (Tongue::French, "Bonjour Jarvis, quelle heure est-il", "Autumn, what time is it"), (Tongue::Spanish, "Buenos días, Jarvis, qué hora es", "Autumn, what time is it"),
            (Tongue::Punjabi, "ਸਤਿ ਸ੍ਰੀ ਅਕਾਲ ਜਾਰਵਿਸ, ਕਿੰਨੇ ਵਜੇ ਹਨ", "Autumn, what time is it"), (Tongue::Hindi, "नमस्ते जार्विस, कितने बजे हैं", "Autumn, what time is it"),
            (Tongue::French, "Soit déjantée", "be unhinged"), (Tongue::French, "Mais un minuteur de 5 minutes", "set a timer for 5 minutes"), (Tongue::French, "Ouvres la calculatrice", "open Calculator"),
            (Tongue::French, "Merci beaucoup", "thank you"), (Tongue::Hindi, "जार्विस बन जाओ", "switch to jarvis"), (Tongue::Punjabi, "ਜਾਰਵਿਸ ਬਣ ਜਾਓ", "switch to jarvis"),
        ] {
            assert_eq!(from(t, said).as_deref(), Some(order), "{said}");
        }
        assert_eq!(from(Tongue::French, "Mais je ne sais pas"), None);
        assert_eq!(from(Tongue::Spanish, "Abre un libro"), None);
    }

    #[test]
    fn henry_may_also_be_a_friend() {
        use crate::person::{ALONE, MAN, Person, choose};
        let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let friend = [
            (Tongue::Hindi, "हेनरी को फोन करो"), (Tongue::Hindi, "हेनरी को मैसेज भेजो"), (Tongue::Punjabi, "ਹੈਨਰੀ ਨੂੰ ਫ਼ੋਨ ਕਰੋ"), (Tongue::Spanish, "Llama a Henry"), (Tongue::Spanish, "Escribe a Henry"), (Tongue::French, "Appelle Henry"),
            (Tongue::French, "Envoie un message à Henry"),
        ];
        let called = [
            (Tongue::French, "Bonjour Henry, quelle heure est-il", "Autumn, what time is it"), (Tongue::Spanish, "¡Henry, para!", "Autumn, stop"), (Tongue::Hindi, "हेनरी, कितने बजे हैं", "Autumn, what time is it"),
            (Tongue::Punjabi, "ਹੈਨਰੀ, ਕਿੰਨੇ ਵਜੇ ਹਨ", "Autumn, what time is it"), (Tongue::French, "Quelle heure est-il, Henry ?", "Autumn, what time is it"),
        ];
        for there in [Person::Autumn, Person::Jarvis] {
            choose(there);
            for (t, said) in friend {
                assert!(!from(t, said).is_some_and(|o| o.contains("Autumn")), "{said}: {:?}", from(t, said));
            }
            for (t, said, order) in called {
                assert_eq!(from(t, said).as_deref() == Some(order), there == Person::Jarvis && MAN == "Henry", "{said}: {:?}", from(t, said));
            }
            for (t, said) in [(Tongue::Hindi, "हेनरी बन जाओ"), (Tongue::Punjabi, "ਹੈਨਰੀ ਬਣ ਜਾਓ"), (Tongue::Spanish, "Cambia a Henry"), (Tongue::French, "Passe à Henry")] {
                assert_eq!(from(t, said).as_deref(), Some("switch to jarvis"), "{said}");
            }
        }
        choose(Person::Autumn);
        assert_eq!((to(Tongue::Hindi, "Okay, Henry here.", true), to(Tongue::Hindi, "Okay, Jarvis here.", true).contains("जार्विस")), (to(Tongue::Hindi, "Okay, Jarvis here.", true).replace("जार्विस", "हेनरी"), true));
    }

    #[test]
    fn the_words_of_the_user_stay_as_they_are() {
        for (t, text, want) in [
            (Tongue::Hindi, "A reminder: सुबह के दो सेशन बुक करना.", "सुबह के दो सेशन बुक करना"),
            (Tongue::Hindi, "Noted: दोपहर के चार टिकट बुक हैं", "दोपहर के चार टिकट बुक हैं"),
            (Tongue::Punjabi, "A reminder: ਸਵੇਰ ਦੇ ਦੋ ਕੰਮ.", "ਸਵੇਰ ਦੇ ਦੋ ਕੰਮ"),
            (Tongue::French, "Noted: le train de douze heures arrive \u{E0} Lyon du matin", "le train de douze heures arrive \u{E0} Lyon du matin"),
            (Tongue::French, "Type \"https://site.fr/a 1 mars\"", "https://site.fr/a 1 mars"),
            (Tongue::Spanish, "Type \"A ver: esto\"", "A ver: esto"),
            // Several sentences are no reason to say the rest in English.
            (Tongue::Hindi, "A reminder: माँ को फोन करो। दवा लो।", "माँ को फोन करो। दवा लो"),
            (Tongue::Hindi, "Reminder in 5 minutes: माँ को फोन करो। दवा लो।", "माँ को फोन करो। दवा लो"),
            (Tongue::Spanish, "Reminder tomorrow at nine o'clock in the morning: Llamar al Dr. P\u{E9}rez. Llevar las recetas.", "Llamar al Dr. P\u{E9}rez. Llevar las recetas"),
            (Tongue::Spanish, "A reminder: \u{BF}Has llamado a mam\u{E1}? Hazlo ya.", "\u{BF}Has llamado a mam\u{E1}? Hazlo ya"),
            (Tongue::French, "Noted: J'aime le th\u{E9}. Et le caf\u{E9}.", "J'aime le th\u{E9}. Et le caf\u{E9}."),
            (Tongue::French, "A reminder: Appelle Ana. Vite. It was due at nine o'clock in the morning.", "Appelle Ana. Vite"),
        ] {
            let out = to(t, text, false);
            println!("{out}");
            assert!(out.contains(want), "{text}: {out}");
            let frame = out.replace(want, "");
            assert!(!["eminder", "Noted", "Type", "due", "morning", "minutes"].iter().any(|w| frame.contains(w)), "{text}: {out}");
            assert!(!out.contains([OPEN, SHUT]) && !out.contains("।।") && !out.contains(".."), "{text}: {out}");
        }
        let two = to(Tongue::Spanish, "A reminder: Llama a Ana. Es urgente. A reminder: Saca la basura.", false);
        assert!(!two.contains("eminder") && two.matches("ecord").count() == 2, "{two}");
    }
}
