//! The small signs, such as a microphone. They are icons of Reicon, so that they look
//! like one family. `assets/reicon.txt` says which one is which.

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Glyph {
    Mic,
    /// The microphone is off.
    MicOff,
    /// She speaks.
    Voice,
    VoiceOff,
    /// She writes.
    Letters,
    Gear,
    Close,
    Check,
    Plus,
    /// It opens a list, and closes it again.
    Down,
    Up,
    /// On to another page, and back to the one before.
    Right,
    Left,
    /// Out into the browser.
    Out,
    Key,
    /// The key that ends a line.
    Enter,
    Keyboard,
    Clock,
    Trash,
    Info,
    Warning,
    Chip,
    Book,
    Hand,
    Search,
    Copy,
    Coffee,
    Globe,
    Person,
    /// This PC.
    Computer,
    Server,
    Lock,
    Download,
    Heart,
    /// The signs of two companies.
    OpenAi,
    Claude,
    /// The moods.
    Smile,
    Briefcase,
    Masks,
    Rocket,
    Ghost,
    Shield,
    File,
    /// This one is filled.
    Stop,
}

impl Glyph {
    /// In the order from above.
    pub const ALL: [Self; 44] = [
        Self::Mic, Self::MicOff, Self::Voice, Self::VoiceOff, Self::Letters, Self::Gear, Self::Close, Self::Check, Self::Plus, Self::Down, Self::Up, Self::Right, Self::Left, Self::Out, Self::Key, Self::Enter,
        Self::Keyboard, Self::Clock, Self::Trash, Self::Info, Self::Warning, Self::Chip, Self::Book, Self::Hand, Self::Search, Self::Copy, Self::Coffee, Self::Globe, Self::Person, Self::Computer,
        Self::Server, Self::Lock, Self::Download, Self::Heart, Self::OpenAi, Self::Claude, Self::Smile, Self::Briefcase, Self::Masks, Self::Rocket, Self::Ghost,
        Self::Shield, Self::File, Self::Stop,
    ];

    /// There is no room in it for thicker lines, or it is an area and has none.
    pub fn dense(self) -> bool {
        matches!(self, Self::Keyboard | Self::Chip | Self::OpenAi | Self::Claude | Self::Stop)
    }
}
