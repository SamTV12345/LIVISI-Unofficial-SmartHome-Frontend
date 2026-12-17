use super::AbilityKind;

/// The range the gateway offers for a thermostat's target temperature, in °C.
pub const TARGET_MIN: f32 = 6.0;
pub const TARGET_MAX: f32 = 30.0;

/// What the outside may ask a device to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    SetSwitch(bool),
    SetTarget(f32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// A target temperature that is not a number or lies outside the range.
    TargetOutOfRange,
}

impl Command {
    /// A target temperature in °C, rounded to the half degree the thermostat knows.
    pub fn set_target(celsius: f32) -> Result<Self, CommandError> {
        if !celsius.is_finite() || !(TARGET_MIN..=TARGET_MAX).contains(&celsius) {
            return Err(CommandError::TargetOutOfRange);
        }
        Ok(Self::SetTarget((celsius * 2.0).round() / 2.0))
    }

    /// The ability a device needs to be given this command.
    pub fn needs(&self) -> AbilityKind {
        match self {
            Self::SetSwitch(_) => AbilityKind::Switch,
            Self::SetTarget(_) => AbilityKind::Thermostat,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_is_rounded_to_the_half_degree() {
        assert_eq!(Command::set_target(21.3), Ok(Command::SetTarget(21.5)));
        assert_eq!(Command::set_target(21.2), Ok(Command::SetTarget(21.0)));
    }

    #[test]
    fn a_target_outside_the_range_or_not_a_number_is_refused() {
        for bad in [5.9, 30.1, f32::NAN, f32::INFINITY, -40.0] {
            assert_eq!(
                Command::set_target(bad),
                Err(CommandError::TargetOutOfRange),
                "{bad}"
            );
        }
        assert!(Command::set_target(TARGET_MIN).is_ok());
        assert!(Command::set_target(TARGET_MAX).is_ok());
    }
}
