package hold;

// Holdout clone cases: renamed Type-2 clones, an exact Type-1 pair and negatives.
public class HoldoutClones {
    public static int pathAlpha(int[] records, int scale) {
        int acc = 0;
        for (int record : records) {
            if (record > 0) {
                acc += record * scale;
            } else {
                acc -= scale;
            }
        }
        if (acc < 0) {
            acc = 0;
        }
        return acc;
    }

    public static int pathBeta(int[] values, int weight) {
        int result = 0;
        for (int value : values) {
            if (value > 0) {
                result += value * weight;
            } else {
                result -= weight;
            }
        }
        if (result < 0) {
            result = 0;
        }
        return result;
    }

    public static int pathGamma(int[] values, int weight) {
        int result = 0;
        for (int value : values) {
            if (value >= 0) {
                result += value * weight;
            } else {
                result -= weight;
            }
        }
        if (result < 0) {
            result = 0;
        }
        return result;
    }

    public static int pathChangedLiteral(int[] values, int weight) {
        int result = 0;
        for (int value : values) {
            if (value > 0) {
                result += value * weight;
            } else {
                result -= weight;
            }
        }
        if (result < 1) {
            result = 0;
        }
        return result;
    }

    public static int exactLeft(int[] records, int width) {
        int acc = 0;
        int idx = 0;
        while (idx < records.length) {
            int item = records[idx];
            if (item % 2 == 0) {
                acc += item * width;
            } else {
                acc -= item;
            }
            idx += 1;
        }
        if (acc < 0) {
            acc = 0;
        }
        return acc;
    }

    public static int exactRight(int[] records, int width) {
        int acc = 0;
        int idx = 0;
        while (idx < records.length) {
            int item = records[idx];
            if (item % 2 == 0) {
                acc += item * width;
            } else {
                acc -= item;
            }
            idx += 1;
        }
        if (acc < 0) {
            acc = 0;
        }
        return acc;
    }
}
