package hold;

public class Main {
    public static void main(String[] args) {
        System.out.println(HoldoutComplexity.boundaryAtLimit(2) + HoldoutComplexity.boundaryOverLimit(2));
        System.out.println(HoldoutComplexity.ternaryChoice(true));
        System.out.println(HoldoutClones.pathAlpha(new int[] {1, 2}, 2) + HoldoutClones.pathBeta(new int[] {1, 2}, 2));
        System.out.println(HoldoutClones.exactLeft(new int[] {1, 2}, 2) + HoldoutClones.exactRight(new int[] {1, 2}, 2));
        System.out.println(HoldoutClones.pathZeta(new int[] {1, 2}, 2));
        System.out.println(HoldoutDead.deadRun());
    }
}
