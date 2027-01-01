//! Chapter 8: Dirty Pipe (CVE-2022-0847), shown in a model. Nothing here
//! calls the kernel: the pipe, its 16 slots and the file's page are plain
//! Rust values, and the functions below copy what Linux 5.8 to 5.16.10 did
//! when a program wrote into a pipe, read from it, or spliced a file into it.

/// Slots in the ring, and the size of one page.
const SLOTS: usize = 16;
const PAGE: usize = 4096;
/// The slot flag "a later write may be added to this slot's page"
/// (PIPE_BUF_FLAG_CAN_MERGE in the kernel).
const CAN_MERGE: u8 = 0x10;

/// Which page a slot points at.
#[derive(Clone, Copy, PartialEq)]
enum Page {
    /// One of the pipe's own pages (slot number k has page k).
    Own(usize),
    /// The file's page in the page cache: the kernel's copy of the file.
    File,
}

/// One slot of the ring: a page, where the bytes start in it, how many
/// there are, and flags.
#[derive(Clone, Copy)]
struct Slot {
    page: Page,
    offset: usize,
    len: usize,
    flags: u8,
}

/// The model: the pipe's ring, its own pages, and the file's page.
/// `head` counts slots filled so far, `tail` slots emptied so far; the
/// slot number is the count modulo 16, as in the kernel.
struct Model {
    slots: [Slot; SLOTS],
    head: usize,
    tail: usize,
    own_pages: Vec<Vec<u8>>,
    file_page: Vec<u8>,
    fixed: bool,
}

impl Model {
    fn new(file_text: &str, fixed: bool) -> Model {
        let mut file_page = vec![0u8; PAGE];
        file_page[..file_text.len()].copy_from_slice(file_text.as_bytes());
        let empty = Slot { page: Page::Own(0), offset: 0, len: 0, flags: 0 };
        Model {
            slots: [empty; SLOTS],
            head: 0,
            tail: 0,
            own_pages: vec![vec![0; PAGE]; SLOTS],
            file_page,
            fixed,
        }
    }

    fn page_mut(&mut self, page: Page) -> &mut Vec<u8> {
        match page {
            Page::Own(k) => &mut self.own_pages[k],
            Page::File => &mut self.file_page,
        }
    }

    /// write(): add the bytes to the last slot's page if that slot may be
    /// merged into and they fit; otherwise fill a new slot with a page of
    /// the pipe's own, and mark it CAN_MERGE. Returns which it did.
    fn write(&mut self, bytes: &[u8]) -> String {
        if self.head > self.tail {
            let last = self.slots[(self.head - 1) % SLOTS];
            let end = last.offset + last.len;
            if last.flags & CAN_MERGE != 0 && end + bytes.len() <= PAGE {
                self.page_mut(last.page)[end..end + bytes.len()].copy_from_slice(bytes);
                self.slots[(self.head - 1) % SLOTS].len += bytes.len();
                return format!("added to slot {}'s page", (self.head - 1) % SLOTS);
            }
        }
        assert!(self.head - self.tail < SLOTS, "the model pipe is full");
        let k = self.head % SLOTS;
        self.own_pages[k][..bytes.len()].copy_from_slice(bytes);
        self.slots[k] = Slot { page: Page::Own(k), offset: 0, len: bytes.len(), flags: CAN_MERGE };
        self.head += 1;
        format!("a new slot, slot {k}")
    }

    /// read(): take up to `n` bytes from the oldest slots. An emptied slot
    /// is free again; its flags are left as they were.
    fn read(&mut self, n: usize) -> Vec<u8> {
        let mut out = Vec::new();
        while self.tail < self.head && out.len() < n {
            let k = self.tail % SLOTS;
            let slot = self.slots[k];
            let take = slot.len.min(n - out.len());
            let page = self.page_mut(slot.page).clone();
            out.extend_from_slice(&page[slot.offset..slot.offset + take]);
            self.slots[k].offset += take;
            self.slots[k].len -= take;
            if self.slots[k].len == 0 {
                self.tail += 1;
            }
        }
        out
    }

    /// splice() from the file: the next slot points at the file's own
    /// page; no byte is copied. The bug: the slot's flags are not set, so
    /// they keep whatever the slot's last user left there.
    fn splice_from_file(&mut self, len: usize) -> usize {
        let k = self.head % SLOTS;
        let slot = &mut self.slots[k];
        slot.page = Page::File;
        slot.offset = 0;
        slot.len = len;
        if self.fixed {
            slot.flags = 0; // the fix, in Linux 5.16.11: buf->flags = 0;
        }
        self.head += 1;
        k
    }

    /// The text in the file's page (up to its first 0 byte).
    fn file_text(&self) -> String {
        let end = self.file_page.iter().position(|&b| b == 0).unwrap_or(PAGE);
        String::from_utf8_lossy(&self.file_page[..end]).to_string()
    }
}

/// A slot's flags, in words.
fn flag_words(flags: u8) -> &'static str {
    if flags & CAN_MERGE != 0 { "CAN_MERGE" } else { "none" }
}

/// The story, once with the bug and once with the fix.
fn story(fixed: bool) {
    let mut pipe = Model::new("hello from the file", fixed);
    // 1. Fill every slot, then read everything: all slots are free again.
    for _ in 0..SLOTS {
        pipe.write(&[b'x'; PAGE]);
    }
    pipe.read(SLOTS * PAGE);
    println!("  1. write 16 full pages, then read them all: head {}, tail {}", pipe.head, pipe.tail);
    println!("     slot 0 is free again; its flags: {}", flag_words(pipe.slots[0].flags));
    // 2. Splice the first 5 bytes of the file into the pipe.
    let k = pipe.splice_from_file(5);
    println!("  2. splice() 5 bytes of the file: slot {k} points at the file's page");
    println!("     its flags: {}", flag_words(pipe.slots[k].flags));
    // 3. An ordinary write into the pipe.
    let text = " FROM THE PIPE";
    let went = pipe.write(text.as_bytes());
    println!("  3. write {text:?}: {went}");
    let read = pipe.read(100);
    println!("  the reader reads: {:?}", String::from_utf8_lossy(&read));
    let now = pipe.file_text();
    let changed =
        if now == "hello from the file" { "unchanged" } else { "CHANGED, and nobody wrote to the file" };
    println!("  the file's page:  {now:?}  ({changed})");
}

/// `conduit dirty`.
pub fn dirty() {
    println!("A model of a Linux pipe: 16 slots of one page, a head and a tail.");
    println!("A file's page sits in the page cache, holding \"hello from the file\".");
    println!();
    println!("With the bug (Linux 5.8 to 5.16.10): splice() leaves a slot's old flags.");
    story(false);
    println!();
    println!("With the fix (Linux 5.16.11 and later): splice() sets the slot's flags to none.");
    story(true);
}
