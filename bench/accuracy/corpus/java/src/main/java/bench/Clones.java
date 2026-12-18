package bench;

// Reviewed duplicate and near-duplicate function cases.
public class Clones {
    public static int cloneAlpha(int[] items, int limit) {
        int total = 0;
        int kept = 0;
        for (int item : items) {
            if (item > limit) {
                total += item;
                kept++;
            } else {
                total -= item;
            }
        }
        if (kept == 0) {
            return 0;
        }
        return total + kept;
    }

    public static int cloneBeta(int[] records, int cap) {
        int accum = 0;
        int count = 0;
        for (int record : records) {
            if (record > cap) {
                accum += record;
                count++;
            } else {
                accum -= record;
            }
        }
        if (count == 0) {
            return 0;
        }
        return accum + count;
    }

    public static int cloneGamma(int[] records, int cap) {
        int accum = 0;
        int count = 0;
        for (int record : records) {
            if (record >= cap) {
                accum += record;
                count++;
            } else {
                accum -= record;
            }
        }
        if (count == 0) {
            return 0;
        }
        return accum + count;
    }

    public static int cloneDelta(int[] values, int floor) {
        int best = 0;
        int hits = 0;
        for (int value : values) {
            if (value < floor) {
                best += floor - value;
                hits++;
            } else {
                best += value - floor;
            }
        }
        if (hits > 3) {
            return best * 2;
        }
        return best;
    }

    public static int cloneEpsilon(int[] numbers, int baseline) {
        int result = 0;
        int matches = 0;
        for (int number : numbers) {
            if (number < baseline) {
                result += baseline - number;
                matches++;
            } else {
                result += number - baseline;
            }
        }
        if (matches > 3) {
            return result * 2;
        }
        return result;
    }

    public static int cloneChangedConstant(int[] numbers, int baseline) {
        int result = 0;
        int matches = 0;
        for (int number : numbers) {
            if (number < baseline) {
                result += baseline - number;
                matches++;
            } else {
                result += number - baseline;
            }
        }
        if (matches > 4) {
            return result * 2;
        }
        return result;
    }

    public static int cloneExactOne(int[] rows, int factor) {
        int total = 0;
        int index = 0;
        while (index < rows.length) {
            int value = rows[index];
            if (value % 2 == 0) {
                total += value * factor;
            } else {
                total -= value;
            }
            index++;
        }
        if (total < 0) {
            total = 0;
        }
        return total;
    }

    public static int cloneExactTwo(int[] rows, int factor) {
        int total = 0;
        int index = 0;
        while (index < rows.length) {
            int value = rows[index];
            if (value % 2 == 0) {
                total += value * factor;
            } else {
                total -= value;
            }
            index++;
        }
        if (total < 0) {
            total = 0;
        }
        return total;
    }

    public static int tinyPairA(int value) {
        return value + 1;
    }

    public static int tinyPairB(int other) {
        return other + 1;
    }
}
