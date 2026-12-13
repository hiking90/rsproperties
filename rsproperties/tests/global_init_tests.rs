// Copyright 2024 Jeff Kim <hiking90@gmail.com>
// SPDX-License-Identifier: Apache-2.0

//! `init` and the global reader, in a process of their own (one test: the
//! directories are set once per process).
//!
//! - `init` sets each directory once, accepts the directory it already
//!   holds and refuses a different one; a refused call sets neither
//!   directory.
//! - A global reader that cannot open the store is not cached: once a
//!   writer has created the store, the next access opens it.

#![cfg(all(feature = "builder", not(target_os = "android")))]

mod common;

use common::{writer, TempDir};
use rsproperties::{Error, PropertyConfig};

#[test]
fn init_is_set_once_and_the_reader_retries() {
    let dir = TempDir::new("rsprops_global_init");
    let socket = dir.path().join("sockets");

    // A refused call sets neither directory: the socket dir conflicts, so
    // the properties dir named with it stays unset.
    rsproperties::init(PropertyConfig::new().socket_dir(&socket)).unwrap();
    let err = rsproperties::init(
        PropertyConfig::new()
            .properties_dir(dir.path().join("other"))
            .socket_dir(socket.join("other")),
    )
    .unwrap_err();
    assert!(matches!(err, Error::AlreadyInitialized(_)), "{err:?}");
    rsproperties::init(
        PropertyConfig::new()
            .properties_dir(dir.path())
            .socket_dir(&socket),
    )
    .expect("the refused call left the properties dir unset");

    // The same directories again succeed; a different one fails.
    rsproperties::init(PropertyConfig::new().properties_dir(dir.path())).unwrap();
    rsproperties::init(PropertyConfig::new().socket_dir(&socket)).unwrap();
    let err = rsproperties::init(PropertyConfig::new().properties_dir(dir.path().join("other")))
        .unwrap_err();
    assert!(matches!(err, Error::AlreadyInitialized(_)), "{err:?}");
    assert_eq!(rsproperties::properties_dir(), dir.path());
    assert_eq!(rsproperties::socket_dir(), socket);

    // No store yet: the reader fails each time, without caching the error.
    for _ in 0..2 {
        match rsproperties::system_properties() {
            Err(e @ Error::Init(_)) => assert!(
                matches!(e.root_cause(),
                    Error::Io(io) if io.kind() == std::io::ErrorKind::NotFound),
                "{e:?}"
            ),
            Err(e) => panic!("expected Error::Init, got {e:?}"),
            Ok(_) => panic!("the store does not exist yet"),
        }
    }
    assert_eq!(
        rsproperties::get_or("test.x", String::from("unset")),
        "unset"
    );

    // The store appears: the next access opens it.
    let _writer = writer(dir.path(), "1");
    let props = rsproperties::system_properties().expect("store created after the first try");
    assert_eq!(props.get("test.x").unwrap(), "1");
    assert_eq!(rsproperties::get::<String>("test.x").unwrap(), "1");
}
