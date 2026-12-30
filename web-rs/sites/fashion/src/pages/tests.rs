//! A few numbers of the plates, pinned to what `FashionPlate.tsx` gives.

use super::*;
use crate::data;
use crate::plate;

#[test]
fn garments_are_cut_as_there() {
    let cut = |look, garment| plate::outline(&data::outfit(look), garment).pop().unwrap_or_default();
    assert_eq!(format!("{:.3}", plate::scale(&data::outfit("glaces-04"))), "0.928");
    assert_eq!(
        cut("glaces-04", "coat"),
        "M89.8 93C86.3 94.9 72 100.9 68.9 104.5C65.8 108.2 70.1 111.2 71.1 114.8C72.1 118.4 73.7 122.3 74.7 126.1C75.8 129.8 76.4 132.9 77.2 137.3C77.9 141.7 78.5 147 79.5 152.3C80.5 157.6 83.4 163.2 83.1 169.1C82.8 175 79.8 181.3 77.9 187.8C76 194.4 73.1 202 71.9 208.4C70.8 214.8 71.5 220 71.1 226.4C70.7 232.8 70 240.1 69.5 247C69 253.9 68.5 260.8 67.9 267.7C67.4 274.6 66.8 282.2 66.3 288.4C65.9 294.6 65.3 302 65.1 304.7Q101.5 310.3 137.9 307.3C137.7 304.7 137.1 297.4 136.7 291.6C136.2 285.8 135.6 278.7 135.1 272.3C134.5 265.9 134 259.4 133.5 253C133 246.5 132.4 239.8 131.9 233.6C131.5 227.4 132.3 222.5 131 215.6C129.7 208.7 126.2 199.6 124 192.2C121.8 184.7 118.5 177.6 117.9 170.9C117.3 164.2 119.7 157.8 120.3 151.7C120.9 145.7 121.1 139.7 121.6 134.7C122 129.7 122.4 126.2 123.1 121.9C123.9 117.7 125.3 113.3 126 109.2C126.7 105.1 127.2 99.4 127.5 97.5L106.2 93Q98 100 89.8 93Z"
    );
    assert_eq!(
        cut("orangerie-01", "boots"),
        "M130.8 363L115.6 363L121.7 397L122.2 412L134.5 415L146 414.2C137 408 133.2 404 132.6 397Z"
    );
}

#[test]
fn every_look_is_drawn_and_an_unknown_id_is_no_page() {
    for look in data::COLLECTIONS.iter().flat_map(|c| &c.looks) {
        let outfit = look.outfit();
        assert_eq!(outfit.layered().len(), outfit.worn.len(), "{}", look.id);
        assert!(!plate::plate(&outfit, None, None).contains("NaN"), "{}", look.id);
    }
    let album = PAGES.iter().find(|p| p.path.ends_with(":id")).expect("the album's page");
    let at = Address::matched(album.path, "/rmh-fashion/collections/versailles", None).expect("its address");
    assert!((album.draw)(&at, &Answers::default()).is_none());
}
