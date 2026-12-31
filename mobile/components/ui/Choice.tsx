import {useMemo} from "react";
import {Pressable, StyleSheet, Text, View} from "react-native";
import {AppPalette} from "@/constants/Colors";
import {useAppColors} from "@/hooks/useAppColors";

type ChoiceProps = {
    options: readonly string[];
    chosen: number;
    onChoose: (index: number) => void;
};

/** One of a few short options. */
export const Choice = ({options, chosen, onChoose}: ChoiceProps) => {
    const appColors = useAppColors();
    const styles = useMemo(() => createStyles(appColors), [appColors]);
    return (
        <View style={styles.choices}>
            {options.map((option, index) => (
                <Pressable
                    key={option}
                    onPress={() => onChoose(index)}
                    accessibilityRole="button"
                    accessibilityState={{selected: index === chosen}}
                    hitSlop={6}
                    style={[styles.choice, index === chosen && styles.choiceChosen]}
                >
                    <Text style={[styles.choiceLabel, index === chosen && styles.choiceLabelChosen]}>{option}</Text>
                </Pressable>
            ))}
        </View>
    );
};

const createStyles = (colors: AppPalette) => StyleSheet.create({
    choices: {
        flexDirection: "row",
        flexWrap: "wrap",
        gap: 8,
        marginBottom: 12
    },
    choice: {
        borderRadius: 999,
        borderWidth: 1,
        borderColor: colors.border,
        backgroundColor: colors.surfaceSoft,
        paddingHorizontal: 12,
        paddingVertical: 7
    },
    choiceChosen: {
        backgroundColor: colors.primarySoft,
        borderColor: colors.primary
    },
    choiceLabel: {
        color: colors.textMuted,
        fontWeight: "600"
    },
    choiceLabelChosen: {
        color: colors.primary
    }
});
