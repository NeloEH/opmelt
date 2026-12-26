use std::{collections::{HashMap, HashSet}, fs, io::{BufRead, BufReader}};

#[derive(Debug, Clone)]
pub enum Lit { Ent(i64), Dec(u64), Txt(Vec<u8>), Arr(Vec<i64>), Otro(u32) }
#[derive(Debug, Clone)]
pub struct Op { pub cod: u32, pub man: u32, pub t1: u32, pub t2: u32, pub tr: u32, pub o1: i64, pub o2: i64, pub res: u32, pub ext: u32, pub c1: i64, pub c2: i64 }
#[derive(Debug, Clone, Default)]
pub struct Fun { pub h1: u64, pub h2: u64, pub last_var: u32, pub args: u32, pub flags: u32, pub nombre: String, pub sitio: String, pub lits: Vec<Lit>, pub ops: Vec<Op>, pub tc: Vec<[u32; 4]>, pub sin_marco: HashMap<usize, String> }

pub struct Nombres { pub num: HashMap<String, u32>, pub nom: HashMap<u32, String> }
pub fn opcodes(ruta: &str) -> Nombres {
    let (mut num, mut nom) = (HashMap::new(), HashMap::new());
    for l in fs::read_to_string(ruta).expect("zend_vm_opcodes.h").lines() {
        let v: Vec<&str> = l.split_whitespace().collect();
        if v.len() == 3 && v[0] == "#define" && v[1].starts_with("ZEND_") {
            if let Ok(n) = v[2].parse::<u32>() { let s = v[1][5..].to_string(); if s.starts_with("VM_") { continue } num.entry(s.clone()).or_insert(n); nom.entry(n).or_insert(s); }
        }
    }
    Nombres { num, nom }
}
fn desesc(s: &str) -> Vec<u8> {
    let b = s.as_bytes(); let mut v = Vec::with_capacity(b.len()); let mut i = 0;
    while i < b.len() { if b[i] == b'%' { v.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap()); i += 3 } else { v.push(b[i]); i += 1 } }
    v
}
pub fn volcado(ruta: &str) -> Vec<Fun> {
    let mut vistos = HashSet::new(); let mut out = vec![]; let mut f = Fun::default(); let mut salta = false;
    for l in BufReader::new(fs::File::open(ruta).expect("volcado")).lines() {
        let l = l.unwrap(); let v: Vec<&str> = l.split(' ').collect();
        match v[0] {
            "F" => {
                let h = |s: &str| u64::from_str_radix(s, 16).unwrap(); let n = |i: usize| v[i].parse::<u32>().unwrap();
                f = Fun { h1: h(v[1]), h2: h(v[2]), last_var: n(4), args: n(6), flags: n(8), nombre: v[9].into(), sitio: v[10].into(), ..Default::default() };
                salta = !vistos.insert((f.h1, f.h2));
            }
            _ if salta => {}
            "L" => f.lits.push(match v[1] {
                "i" => Lit::Ent(v[2].parse().unwrap()), "d" => Lit::Dec(u64::from_str_radix(v[2], 16).unwrap()), "s" => Lit::Txt(desesc(v[2])),
                "a" => Lit::Arr(v[2..].iter().map(|x| x.parse().unwrap()).collect()), t => Lit::Otro(t.parse().unwrap()) }),
            "O" => { let n: Vec<i64> = v[1..].iter().map(|x| x.parse().unwrap()).collect();
                f.ops.push(Op { cod: n[0] as u32, man: n[1] as u32, t1: n[2] as u32, t2: n[3] as u32, tr: n[4] as u32, o1: n[5], o2: n[6], res: n[7] as u32, ext: n[8] as u32, c1: n[9], c2: n[10] }) }
            "N" => { f.sin_marco.insert(v[1].parse().unwrap(), v[2].into()); }   // funcion interna sin marco: numero de instruccion y nombre
            "T" => { let n: Vec<u32> = v[1..].iter().map(|x| x.parse().unwrap()).collect(); f.tc.push([n[0], n[1], n[2], n[3]]) }
            "E" => out.push(std::mem::take(&mut f)),
            _ => {}
        }
    }
    out.sort_by_key(|f| (f.h1, f.h2));
    out
}
