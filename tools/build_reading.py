# Menyusun assets/reading/reading.bin dari IPADIC (https://github.com/taku910/mecab, folder mecab-ipadic).
# Taruh hasil clone mecab di folder m, lalu: python3 build_reading.py
import csv,struct,zlib,re,sys
D='m/mecab-ipadic/'
files='Adj Adnominal Adverb Auxil Conjunction Filler Interjection Noun.adjv Noun.adverbal Noun Noun.demonst Noun.nai Noun.number Noun.others Noun.verbal Postp-col Postp Prefix Suffix Verb Noun.place Noun.name'.split()
kana=re.compile('^[ぁ-ゖー]+$'); jp=re.compile('^[々〆ぁ-ゖァ-ヺー一-鿿]+$')
E={}
for f in files:
    for r in csv.reader(open(D+f+'.csv',encoding='euc-jp',errors='ignore')):
        s,l,rr,c=r[0],int(r[1]),int(r[2]),int(r[3])
        read=r[11] if len(r)>11 else ''; pron=r[12] if len(r)>12 else read
        if not jp.match(s) or not read or len(s)>12: continue
        if f=='Noun.place' and (len(s)>3 or c>7000): continue
        if f=='Noun.name' and (len(s)>3 or c>7500): continue
        if re.match('^[ァ-ヺー]+$',s): continue   # katakana dibaca langsung
        if len(read)==len(pron): read=''.join(p if (a,p) in (('ハ','ワ'),('ヘ','エ')) else a for a,p in zip(read,pron))
        if not re.match('^[ァ-ヶー]+$',read): continue
        join=r[4]=='助動詞' or r[5]=='接尾' or (r[4]=='助詞' and s in('て','で','ば','ちゃ','じゃ','たり','だり','ちゃう') and r[5]=='接続助詞')
        join=join or (r[4]=='動詞' and r[5]=='非自立' and re.match('^(て|で|ちゃ|じゃ|と)[るたてくっいけこらろ]?$',s) is not None)
        k=(s,l,rr); 
        if k not in E or E[k][0]>c: E[k]=(c,read,join)
# Kata yang di lagu hampir selalu dibaca begini
for s,want in {'一人':'ヒトリ','二人':'フタリ','明日':'アシタ','私':'ワタシ','今日':'キョウ','昨日':'キノウ','貴方':'アナタ','君':'キミ','一つ':'ヒトツ','日々':'ヒビ','何処':'ドコ','此処':'ココ','今':'イマ','夜':'ヨル','空':'ソラ','風':'カゼ','雨':'アメ','涙':'ナミダ','心':'ココロ','夢':'ユメ','声':'コエ','瞳':'ヒトミ','星':'ホシ','花':'ハナ','僕':'ボク','俺':'オレ','道':'ミチ','時':'トキ','光':'ヒカリ','側':'ソバ','傍':'ソバ','上':'ウエ','下':'シタ','中':'ナカ','外':'ソト','前':'マエ','後':'アト','方':'ホウ','人':'ヒト','日':'ヒ','月':'ツキ','海':'ウミ','街':'マチ','町':'マチ','色':'イロ','音':'オト','歌':'ウタ','胸':'ムネ','手':'テ','目':'メ','影':'カゲ','朝':'アサ','嘘':'ウソ','胸の奥':None}.items():
    for k in [k for k in E if k[0]==s and want]:
        c,read,j=E[k]
        if not j: E[k]=(c-(7000 if s in('一人','二人') else 2500) if read==want else c+1500,read,j)
# untuk ejaan dan jenis kata yang sama, simpan bacaan termurah saja
print(len(E))
ids=sorted({k[1] for k in E}|{0}); idr=sorted({k[2] for k in E}|{0})
assert all(k[1]==k[2] for k in E), 'beda'
n=len(ids); pos={v:i for i,v in enumerate(ids)}
M=[[0]*n for _ in range(n)]
fh=open(D+'matrix.def'); next(fh)
for line in fh:
    a,b,c=map(int,line.split())
    if a in pos and b in pos: M[pos[a]][pos[b]]=c
# kelompokkan jenis kata yang baris dan kolomnya hampir sama
Q=100
q=lambda c:max(-127,min(127,round(c/Q)))
sig={}
cls=[]; reps=[]
for i in range(n):
    key=(tuple(q(v)//3 for v in M[i]),tuple(q(M[j][i])//3 for j in range(n)))
    if key not in sig: sig[key]=len(reps); reps.append(i)
    cls.append(sig[key])
m=len(reps); print('jenis',n,'->',m)
mat=bytes((q(M[a][b]))&255 for a in reps for b in reps)
rows={}
for (s,l,r),(c,read,join) in E.items():
    k=(s,cls[pos[l]],join)
    if k not in rows or rows[k][0]>c: rows[k]=(c,read)
rows=sorted((s.encode(),c,j,v[0],v[1]) for (s,c,j),v in rows.items())
print('kata',len(rows))
A=bytearray();B=bytearray();C=bytearray();K=bytearray();L=bytearray();prev=b''
for s,c,j,cost,read in rows:
    p=0
    while p<min(len(s),len(prev)) and s[p]==prev[p]: p+=1
    A.append(p); A.append(len(s)-p); B+=s[p:]; prev=s
    C+=struct.pack('<H',c|(j<<15)); K.append(max(0,min(255,(cost+4000)//75)))
    # bacaan yang sama dengan ejaan hiragananya tidak perlu disimpan
    hira=''.join(chr(ord(x)-96) if 'ァ'<=x<='ヶ' else x for x in read)
    # akhiran hiragana yang sama dengan ejaannya dipotong
    t=s.decode(); cutn=0
    while cutn<len(t) and cutn<len(hira) and t[-1-cutn]==hira[-1-cutn] and 'ぁ'<=t[-1-cutn]<='ゖ': cutn+=1
    h=hira[:len(hira)-cutn]
    L+=bytes([len(h),cutn])+bytes((0xF0 if x=='ー' else ord(x)-0x3040) for x in h)
C2=bytes(C[0::2])+bytes(C[1::2])
body=struct.pack('<6I',len(rows),m,len(A),len(B),len(L),cls[pos[0]])+mat+bytes(A)+bytes(B)+C2+bytes(K)+bytes(L)
o=zlib.compressobj(9,zlib.DEFLATED,-15,9); z=o.compress(body)+o.flush()
print({'mat':len(zlib.compress(mat,9)),'A':len(zlib.compress(bytes(A),9)),'B':len(zlib.compress(bytes(B),9)),'C':len(zlib.compress(C2,9)),'K':len(zlib.compress(bytes(K),9)),'L':len(zlib.compress(bytes(L),9))},len(body),len(z))
open('reading.bin','wb').write(struct.pack('<I',len(body))+z)
