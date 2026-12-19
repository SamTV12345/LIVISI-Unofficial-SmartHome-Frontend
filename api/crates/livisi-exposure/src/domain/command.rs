use super::AbilityKind;

/// The range the gateway offers for a thermostat's target temperature, in °C.
pub const TARGET_MIN: f32 = 6.0;
pub const TARGET_MAX: f32 = 30.0;

/// What the outside may ask a device to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    SetSwitch(bool),
    SetTarget(f32),
    /// Switches a light on or off.
    SetLight(bool),
    /// Sets the brightness of a light, in percent (0-100).
    SetBrightness(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    /// A target temperature that is not a number or lies outside the range.
    TargetOutOfRange,
    /// A brightness above 100 percent.
    BrightnessOutOfRange,
}

impl Command {
    /// A target temperature in °C, rounded to the half degree the thermostat knows.
    pub fn set_target(celsius: f32) -> Result<Self, CommandError> {
        if !celsius.is_finite() || !(TARGET_MIN..=TARGET_MAX).contains(&celsius) {
            return Err(CommandError::TargetOutOfRange);
        }
        Ok(Self::SetTarget((celsius * 2.0).round() / 2.0))
    }

    /// A brightness in percent; anything above 100 is refused.
    pub fn set_brightness(percent: u8) -> Result<Self, CommandError> {
        if percent > 100 {
            return Err(CommandError::BrightnessOutOfRange);
        }
        Ok(Self::SetBrightness(percent))
    }

    /// The ability a device needs to be given this command.
    pub fn needs(&self) -> AbilityKind {
        match self {
            Self::SetSwitch(_) => AbilityKind::Switch,
            Self::SetTarget(_) => AbilityKind::Thermostat,
            Self::SetLight(_) | Self::SetBrightness(_) => AbilityKind::Light,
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
    fn a_brightness_is_a_percentage() {
        assert_eq!(Command::set_brightness(0), Ok(Command::SetBrightness(0)));
        assert_eq!(
            Command::set_brightness(100),
            Ok(Command::SetBrightness(100))
        );
        assert_eq!(
            Command::set_brightness(101),
            Err(CommandError::BrightnessOutOfRange)
        );
    }

    #[test]
    fn light_commands_need_a_light() {
        assert_eq!(Command::SetLight(true).needs(), AbilityKind::Light);
        assert_eq!(Command::SetBrightness(5).needs(), AbilityKind::Light);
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
