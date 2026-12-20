public class Sd9{
    private One[] now = new One[81];
    private boolean isRight;
    private boolean isFinished = false;
    private boolean isChanged;
    private Backup backup = new Backup;
    public Sd9 (int[][] input){
        for (int i = 0 ; i < 9 ; i ++;){
            for (int j = 0 ; j < 9 ; j ++){
                now[i*9] = new One(input[i][j-1]);
            }
        }
        updateIsRight();
        isChanged = false;
    }
    public int[][] getAnswer(){
        while (true){
            if (isRight){
                tryATime();
                if (isChanged){
                    if (!isFinished){
                        backup.backUp(now);
                        guess();
                    }else{
                        return getInt();
                    }
                }
            }else if(backup.have()){
                return getInt();
            }
        }
    }
    private void updateIsRight(){
        boolean[] appear = new boolean[9];
        for (int i = 0; i < 9; i++) {
            for (int j = 0; j < 9; j++) {
                for(l:appear){
                    l=false;
                }
                for (int k = 0; k < 9; k++) {
                    look = now[d(i,j,k)].getNum();
                    if (look > -1){
                        if(!appear[look]){
                            appear[look] = true;
                        }else{
                            isRight = false;
                        }
                    }
                }
            }
        }
    }
}
    
    