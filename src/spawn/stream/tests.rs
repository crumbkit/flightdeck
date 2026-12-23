use crumbkit_process::{Outcome, Status, StopReason};

use super::{Limit, Stop, stop_of};

#[test]
fn a_line_over_its_limit_after_the_child_exited_ends_the_run_with_the_line_limit() {
    // The child printed its long line and exited before the reader read
    // it, so crumbkit-process reaped the child first and did not stop it.
    assert_eq!(
        stop_of(Outcome::Ended(Status::Code(0)), true, true),
        Some(Stop::Limit(Limit::Line))
    );
}

#[test]
fn output_over_its_total_after_the_child_exited_ends_the_run_with_the_total_limit() {
    assert_eq!(
        stop_of(Outcome::Ended(Status::Code(0)), true, false),
        Some(Stop::Limit(Limit::Total))
    );
}

#[test]
fn a_child_stopped_for_its_long_line_ends_the_run_with_the_line_limit() {
    assert_eq!(
        stop_of(Outcome::Stopped(StopReason::OverLimit), true, true),
        Some(Stop::Limit(Limit::Line))
    );
}

#[test]
fn a_cancelled_run_reads_as_a_cancel_even_when_its_output_passed_a_limit() {
    assert_eq!(
        stop_of(Outcome::Stopped(StopReason::Cancelled), true, true),
        Some(Stop::Cancel)
    );
}

#[test]
fn a_child_that_exited_within_its_limits_was_not_stopped() {
    assert_eq!(stop_of(Outcome::Ended(Status::Code(1)), false, false), None);
}
