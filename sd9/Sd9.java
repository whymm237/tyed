public class Sd9{
    private One[] now = new One[81];
    private boolean isRight;
    private boolean isChanged;
    private Backup backup = new Backup;
    public Sd9 (int[][] input){
        for (int i = 0 ; i < 9 ; i ++;){
            for (int j = 0 ; j < 9 ; j ++){
                now[i*9] = new One(input[i][j-1]);
            }
        }
        updateIsRight();
    }
}
    
    