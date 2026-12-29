//! The document is not laid out for each of its many images (markdown 6,
//! images-in-the-core).

#![cfg(feature = "pictures")]

mod images_common;

use images_common::{Client, png, write};
use pathlamp_core::ImageStep::{Picture, Size};

const MANY: usize = 500;

/// A document of as many images, each a file of its own.
fn client() -> Client {
    let one = |n: usize| format!("Text\n\n![{n}]({n}.png)\n\n");
    let mut client = Client::of("", &[]);
    let bytes = png(30, 30);
    for n in 0..MANY {
        write(&client.path(&format!("{n}.png")), &bytes);
    }
    client.reload(&(0..MANY).map(one).collect::<String>());
    client
}

/// It is laid out each time that the drawings are others: when a job with sizes
/// ends, and not when a bitmap comes.
#[test]
fn the_sizes_of_many_come_in_a_few_layouts_and_the_bitmaps_in_none() {
    let mut client = client();
    let (mut before, mut layouts) = (client.known(), 0);
    loop {
        let (drawn, news) = client.ask();
        layouts += usize::from(drawn != before);
        before = drawn;
        if !news && !client.session.drawings_under_way(&client.document) {
            break;
        }
        if client.running() > 0 {
            client.wait();
        }
    }
    assert_eq!(before.len(), MANY);
    assert_eq!(client.door.of(Size).len(), MANY);
    assert_eq!(client.door.of(Picture).len(), MANY);
    // A job reads for half a second, or as long as those on the screen take: a
    // slow machine needs a few.
    assert!(layouts <= MANY / 10, "{layouts} layouts");
}
