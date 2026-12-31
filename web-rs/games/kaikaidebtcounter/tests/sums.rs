//! How money and time are written, against what the TypeScript writes.

use kaikaidebtcounter::engine::debt::{
    format_compact, format_debt, format_month, iso, micro_digits, odometer_decimals,
};

#[test]
fn money_and_time_are_written_as_react_writes_them() {
    assert_eq!(format_debt(1234.5), "$12.35");
    assert_eq!(format_debt(214_748_364_700.0), "$2,147,483,647.00");
    assert_eq!(
        [format_compact(99_999.0), format_compact(123_456_700.0), format_compact(99_999_999.0)],
        ["$999.99", "$1.2M", "$1M"]
    );
    assert_eq!(format_month(1_717_200_000_000.0), "Jun 2024");
    assert_eq!(iso(1_767_225_600_123.0), "2026-01-01T00:00:00.123Z");
    assert_eq!((odometer_decimals(0.0), micro_digits(1234.5678, 3).as_str()), (0, "567"));
}
