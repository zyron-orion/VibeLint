package bench;

// Cross-file duplicate member for the clone group.
public class CloneOther {
    public static int cloneZeta(int[] entries, int bound) {
        int sumValue = 0;
        int keptValue = 0;
        for (int entry : entries) {
            if (entry > bound) {
                sumValue += entry;
                keptValue++;
            } else {
                sumValue -= entry;
            }
        }
        if (keptValue == 0) {
            return 0;
        }
        return sumValue + keptValue;
    }
}
