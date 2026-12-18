package hold;

public class HoldoutClonesOther {
    public static int pathZeta(int[] entries, int multiplier) {
        int total = 0;
        for (int entry : entries) {
            if (entry > 0) {
                total += entry * multiplier;
            } else {
                total -= multiplier;
            }
        }
        if (total < 0) {
            total = 0;
        }
        return total;
    }
}
