public class Sd9TestDrive{
    public static void main (String[] args){
        String[] input = new String[9];
        for (int i = 0 ; i < 9 ; i ++;){
            //String[i] = input(f"Line {i+1})")
        }
        int[][] question = new int[9][9];
        for (int i = 0 ; i < 9 ;i ++;){
            int[] line = input[i];
            for (int j = 0 ; j < 9 ; j ++){
                question[i][j] = line%10;
                line = int(line);
            }
        Sd9 s = new Sd9(question);
        int[][] answer = new int[9][9];
        answer = s.getAnswer;
        String p = "";
         for (int i = 0 ; i < 9 ; i ++;){
             for (int j = 0 ; j < 9 ; j ++){
                p += "\n";
            }
        }
        System.out.println(p);
    }
}