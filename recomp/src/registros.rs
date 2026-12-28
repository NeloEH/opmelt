//! Version en registros de una funcion con bucles: los numeros viven en variables de C (registros del procesador), no en la memoria de PHP, y su tipo se
//! comprueba al entrar, no en cada operacion. Si algo se sale de lo previsto (desborda, cambia de tipo, falta un indice), los valores vuelven al marco de PHP
//! y sigue la version de siempre en esa misma instruccion. Lo que aqui no se sabe hacer se hace con el codigo de siempre, con todo guardado antes.
//! El tipo de cada hueco del marco se sigue instruccion a instruccion (Est); al juntarse dos caminos con tipos distintos se pasa a uno que sirva para los dos.
use crate::{emite::{Clase, Emisor}, lee::{Fun, Lit, Op}};
use std::{cell::{Cell, RefCell}, collections::{BTreeMap, BTreeSet}, fmt::Write};

/// M en memoria, N sin definir, Z null, L entero, D decimal, B logico, C texto de un caracter, T cualquiera de los anteriores con su tipo al lado,
/// A tabla o texto en memoria con sus datos a mano, P puntero a un valor prestado (sin contar), W puntero a un valor que se va a modificar,
/// F la variable de un foreach: un puntero al elemento de la tabla que se recorre, que la sujeta mientras tanto, o a su propio hueco del marco.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ty { M, N, Z, L, D, B, C, T, A, P, W, F }
use Ty::*;
/// l: el marco de PHP ya tiene este mismo valor.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Ra { t: Ty, l: bool }
type Est = Vec<Ra>;
const MEM: Ra = Ra { t: M, l: true };
struct Sal { a: usize, e: Est, pre: String }
type Paso = (String, Vec<Sal>);
const K: u32 = 1;
const CV: u32 = 8;
fn temp(t: u32) -> bool { t & 6 != 0 }
fn sl(off: i64) -> usize { (off as usize - 80) / 16 }
fn of(s: usize) -> usize { s * 16 + 80 }
#[derive(PartialEq, Clone, Copy, Debug)]
enum Pista { Num, Verd, Cont, Letra, Otro }

/// Funcion sin efectos: solo numeros propios y llamadas a otras iguales. Se llama como una funcion de C; si algo falla se abandona y PHP la repite desde el principio.
#[derive(Clone, Debug)]
pub struct Pura { pub id: String, pub par: Vec<Ty>, pub ret: Ty }
pub type Puras = BTreeMap<String, Pura>;

pub struct Reg<'a> { e: &'a Emisor<'a>, f: &'a Fun, modo: u8, pura: Option<(String, Vec<Ty>, Option<Ty>)>, puras: &'a Puras, gnum: RefCell<BTreeSet<usize>>, garr: RefCell<BTreeSet<usize>>, usa_u: Cell<bool>, usa_k: Cell<bool>, ret: Cell<Option<Ty>>, llama: RefCell<BTreeSet<(i64, String, u8)>>, ns: usize, prin: bool, espia: bool, dentro: RefCell<Option<Vec<bool>>>, usos: RefCell<BTreeMap<i64, Pista>> }

fn entero(t: Ty) -> bool { matches!(t, L | B | Z) }
fn ctipo(t: Ty) -> &'static str { match t { D => "double", T => "opn", _ => "zend_long" } }
/// Valor de C con su tipo al lado.
fn opn(t: Ty, x: &str) -> String {
    match t { T => x.into(), D => format!("KDd({x})"), L => format!("KL({x})"), B => format!("KB({x})"), C => format!("KC({x})"), _ => "KZ()".into() }
}
fn escribe(p: &str, t: Ty, x: &str) -> String {
    match t { L => format!("ZVAL_LONG({p}, {x});"), D => format!("ZVAL_DOUBLE({p}, {x});"), B => format!("ZVAL_BOOL({p}, {x});"), Z => format!("ZVAL_NULL({p});"), C => format!("ZVAL_CHAR({p}, {x});"), _ => format!("esc_t({p}, {x});") }
}
fn codigo(t: Ty, x: &str) -> String { match t { L => "4".into(), D => "5".into(), B => format!("(2 + {x})"), Z => "1".into(), C => "6".into(), _ => format!("{x}.t") } }

/// Lo que esta en memoria y se puede leer con sitio().
fn enmem(t: Ty) -> bool { matches!(t, M | A | P | F) }

impl<'a> Reg<'a> {
    fn n(&self, i: usize) -> &str { self.e.n(&self.f.ops[i]) }
    fn u(&self) -> Ty { self.usa_u.set(true); match self.modo { 0 => L, 1 => D, _ => T } }
    /// Declara la variable de C `nom` con el operando. None: aqui no se puede.
    fn toma(&self, nom: &str, t: u32, idx: i64, c: i64, e: &Est, s: &mut String) -> Option<Ty> {
        if t == K {
            return Some(match &self.f.lits[idx as usize] {
                Lit::Ent(x) if *x != i64::MIN => { let _ = write!(s, "const zend_long {nom} = {x}L; "); L }
                Lit::Dec(x) => { let _ = write!(s, "const double {nom} = a_dbl({x}ull); "); D }
                Lit::Otro(1) => { let _ = write!(s, "const zend_long {nom} = 0; "); Z }
                Lit::Otro(x @ (2 | 3)) => { let _ = write!(s, "const zend_long {nom} = {}; ", x - 2); B }
                Lit::Txt(v) if v.len() == 1 => { let _ = write!(s, "const zend_long {nom} = {}; ", v[0]); C }
                _ => return None,
            });
        }
        if t == 0 { return None }
        let ty = e[sl(c)].t;
        match ty {
            L | B | C => { let _ = write!(s, "zend_long {nom} = l{c}; "); }
            D => { let _ = write!(s, "double {nom} = d{c}; "); }
            T => { let _ = write!(s, "opn {nom} = t{c}; "); }
            Z => { let _ = write!(s, "zend_long {nom} = 0; "); }
            N | W => return None,
            M | A | P | F => {
                if self.pura.is_some() { return None }
                if t == CV { self.gnum.borrow_mut().insert(sl(c)); }
                return Some(self.lee(nom, &Self::gasta(t, ty, c), self.u(), s));
            }
        }
        Some(ty)
    }
    /// Donde esta en memoria un operando que no esta en un registro.
    fn sitio(t: Ty, c: i64) -> String { match t { P => format!("p{c}"), F => format!("DER(p{c})"), _ => format!("DER(V({c}))") } }
    /// Igual, para un numero que se lee y se gasta. Un temporal puede ser una referencia (lo que da una funcion &f()): no pasa por numero, y PHP lo lee y lo suelta.
    fn gasta(t: u32, ty: Ty, c: i64) -> String { if temp(t) && ty == M { format!("V({c})") } else { Self::sitio(ty, c) } }
    /// Lee un valor de memoria suponiendo su tipo; si no es ese, @F.
    fn lee(&self, nom: &str, q: &str, u: Ty, s: &mut String) -> Ty {
        let _ = match u {
            L => write!(s, "zval *{nom}_ = {q}; if (UNEXPECTED(Z_TYPE_P({nom}_) != IS_LONG)) goto @F; zend_long {nom} = Z_LVAL_P({nom}_); "),
            D => write!(s, "zval *{nom}_ = {q}; if (UNEXPECTED(Z_TYPE_P({nom}_) != IS_DOUBLE)) goto @F; double {nom} = Z_DVAL_P({nom}_); "),
            C => write!(s, "zval *{nom}_ = {q}; if (UNEXPECTED(!una_letra({nom}_))) goto @F; zend_long {nom} = (uint8_t) Z_STRVAL_P({nom}_)[0]; "),
            _ => write!(s, "opn {nom}; if (UNEXPECTED(!lee_t({q}, &{nom})) || UNEXPECTED({nom}.t == IS_UNDEF)) goto @F; "),
        };
        u
    }
    /// Igual, pero solo enteros (claves, %, desplazamientos).
    fn ent(&self, nom: &str, t: u32, idx: i64, c: i64, e: &Est, s: &mut String) -> Option<()> {
        if t != K && t != 0 && enmem(e[sl(c)].t) {
            if self.pura.is_some() { return None }
            if t == CV { self.gnum.borrow_mut().insert(sl(c)); }
            if nom == "k" { self.usa_k.set(true); }
            self.lee(nom, &Self::gasta(t, e[sl(c)].t, c), L, s);
            return Some(());
        }
        let x = format!("{nom}_o");
        match self.toma(&x, t, idx, c, e, s)? {
            L => { let _ = write!(s, "zend_long {nom} = {x}; "); }
            T => { let _ = write!(s, "if (UNEXPECTED({x}.t != IS_LONG)) goto @F; zend_long {nom} = {x}.l; "); }
            _ => return None,
        }
        Some(())
    }
    fn pon(&self, e: &mut Est, off: i64, t: Ty, x: &str) -> String {
        e[sl(off)] = Ra { t, l: false };
        match t { L | B | C => format!("l{off} = {x}; "), D => format!("d{off} = {x}; "), T => format!("t{off} = {x}; "), _ => String::new() }
    }
    fn mata(&self, o: &Op, e: &mut Est) { if temp(o.t1) { e[sl(o.c1)] = MEM } if temp(o.t2) { e[sl(o.c2)] = MEM } }
    fn guarda(&self, s: usize, r: Ra) -> String {
        let o = of(s);
        if r.l { return String::new() }
        match r.t {
            M | A | N => String::new(),
            Z => format!("ZVAL_NULL(V({o})); "),
            P => format!("ZVAL_COPY(V({o}), p{o}); "),
            F => format!("if (p{o} != V({o})) {{ ZVAL_COPY(V({o}), p{o}); p{o} = V({o}); }} "),
            W => format!("ZVAL_INDIRECT(V({o}), p{o}); "),
            D => format!("ZVAL_DOUBLE(V({o}), d{o}); "),
            T => format!("esc_t(V({o}), t{o}); "),
            t => format!("{} ", escribe(&format!("V({o})"), t, &format!("l{o}"))),
        }
    }
    fn guarda_todo(&self, e: &Est) -> String { e.iter().enumerate().map(|(s, r)| self.guarda(s, *r)).collect() }
    fn vista(o: usize) -> String { format!("vista(DER(V({o})), &k{o}, &n{o}, &w{o}, &s{o}, &m{o}); ") }
    fn vistas(&self, e: &Est) -> String { e.iter().enumerate().filter(|(_, r)| r.t == A).map(|(s, _)| Self::vista(of(s))).collect() }
    /// Del marco a su registro, comprobando el tipo.
    fn carga(&self, s: usize, t: Ty, falla: &str) -> String {
        let o = of(s);
        match t {
            L => format!("if (UNEXPECTED(Z_TYPE_P(V({o})) != IS_LONG)) goto {falla}; l{o} = Z_LVAL_P(V({o})); "),
            D => format!("if (UNEXPECTED(Z_TYPE_P(V({o})) != IS_DOUBLE)) goto {falla}; d{o} = Z_DVAL_P(V({o})); "),
            B => format!("if (UNEXPECTED((Z_TYPE_P(V({o})) | 1) != IS_TRUE)) goto {falla}; l{o} = Z_TYPE_P(V({o})) == IS_TRUE; "),
            N => format!("if (UNEXPECTED(Z_TYPE_P(V({o})) != IS_UNDEF)) goto {falla}; "),
            Z => format!("if (UNEXPECTED(Z_TYPE_P(V({o})) != IS_NULL)) goto {falla}; "),
            C => format!("if (UNEXPECTED(!una_letra(V({o})))) goto {falla}; l{o} = (uint8_t) Z_STRVAL_P(V({o}))[0]; "),
            T => format!("if (UNEXPECTED(!lee_t(V({o}), &t{o}))) goto {falla}; "),
            A => Self::vista(o),
            F => format!("p{o} = V({o}); "),
            _ => String::new(),
        }
    }
    fn une(a: Ra, b: Ra) -> Ra {
        if a.t == F || b.t == F { return Ra { t: F, l: false } }
        if a.t == b.t { return Ra { t: a.t, l: a.l && b.l } }
        if a.t == A || b.t == A { return Ra { t: A, l: true } }
        let esc = |t| matches!(t, N | Z | L | D | B | C | T);
        if esc(a.t) && esc(b.t) { return Ra { t: T, l: a.l && b.l } }
        MEM
    }
    fn conv(&self, de: &Est, a: &Est) -> String {
        let mut c = String::new();
        for s in 0..de.len() {
            let (x, y) = (de[s], a[s]); let o = of(s);
            if x.t == y.t { continue }
            match y.t {
                T => { let v = match x.t { D => format!("d{o}"), N => { let _ = write!(c, "t{o} = KN(); "); continue } _ => format!("l{o}") }; let _ = write!(c, "t{o} = {}; ", opn(x.t, &v)); }
                A => { c.push_str(&self.guarda(s, x)); c.push_str(&Self::vista(o)); }
                F => { c.push_str(&self.guarda(s, x)); let _ = write!(c, "p{o} = V({o}); "); }
                _ if self.pura.is_some() => {}   // no tiene marco propio: lo que no esta en un registro es que ya no hace falta
                _ => { c.push_str(&self.guarda(s, x)); if x.t == P && a.iter().any(|r| r.t == A) { let _ = write!(c, "if (Z_TYPE_P(p{o}) == IS_ARRAY) {{ {}}} ", self.vistas(a)); } }
            }
        }
        c
    }
    /// Para que se usara el temporal que va a dejar la instruccion i.
    fn pista(&self, off: i64, i: usize) -> Pista {
        for k in i + 1..self.f.ops.len() {
            let o = &self.f.ops[k]; let (u1, u2) = (temp(o.t1) && o.c1 == off, temp(o.t2) && o.c2 == off);
            if u1 || u2 { return self.uso(k, u1) }
        }
        Pista::Otro
    }
    fn uso(&self, k: usize, u1: bool) -> Pista {
        let o = &self.f.ops[k]; let n = self.n(k);
        let sig = |x: &Op| if x.tr & 8 != 0 { self.uso_cv(x.res as i64) } else { self.pista(x.res as i64, k) };
        match n {
            "ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "POW" | "SL" | "SR" | "BW_AND" | "BW_OR" | "BW_XOR" | "BW_NOT" | "SPACESHIP" | "PRE_INC" | "PRE_DEC" | "POST_INC" | "POST_DEC" => Pista::Num,
            "CAST" if o.ext == 4 || o.ext == 5 => Pista::Num,
            "IS_SMALLER" | "IS_SMALLER_OR_EQUAL" => { let (t, x) = if u1 { (o.t2, o.o2) } else { (o.t1, o.o1) }; if t == K && self.pista_lit(x) == Pista::Letra { Pista::Letra } else { Pista::Num } }
            "JMPZ" | "JMPNZ" | "JMPZ_EX" | "JMPNZ_EX" | "BOOL" | "BOOL_NOT" => Pista::Verd,
            "FETCH_DIM_R" | "FETCH_DIM_IS" | "ISSET_ISEMPTY_DIM_OBJ" | "ASSIGN_DIM" | "ASSIGN_DIM_OP" | "FETCH_DIM_W" | "FETCH_DIM_RW" | "UNSET_DIM" if !u1 => if self.modo == 4 { Pista::Cont } else { Pista::Num },
            "FETCH_DIM_R" | "FETCH_DIM_IS" | "FETCH_LIST_R" => if (self.clave_ent(o) || self.clave_txt(o)) && sig(o) != Pista::Otro { Pista::Cont } else { Pista::Otro },
            "ISSET_ISEMPTY_DIM_OBJ" => if self.clave_ent(o) || self.clave_txt(o) { Pista::Cont } else { Pista::Otro },
            "COUNT" => Pista::Cont, "SWITCH_LONG" => Pista::Num,
            "IS_IDENTICAL" | "IS_NOT_IDENTICAL" | "IS_EQUAL" | "IS_NOT_EQUAL" | "CASE" | "CASE_STRICT" => {
                let (t, x, c) = if u1 { (o.t2, o.o2, o.c2) } else { (o.t1, o.o1, o.c1) };
                if t == K { return self.pista_lit(x) }
                if t == CV { return match self.uso_cv(c) { Pista::Letra => Pista::Letra, Pista::Num => Pista::Num, _ => Pista::Otro } }
                // Dos temporales: letras si alguno sale de un texto.
                let texto = |t: u32, c: i64| temp(t) && (0..k).rev().find(|j| temp(self.f.ops[*j].tr) && self.f.ops[*j].res as i64 == c).map_or(false, |j| self.n(j) == "FETCH_DIM_R" && self.f.ops[j].t1 == CV && self.es_texto(self.f.ops[j].c1));
                if texto(o.t1, o.c1) || texto(o.t2, o.c2) { Pista::Letra } else { Pista::Otro }
            }
            "CONCAT" | "FAST_CONCAT" => Pista::Cont,
            "ASSIGN_OP" if !u1 && o.ext == 8 => Pista::Cont,
            "QM_ASSIGN" | "COALESCE" => sig(o),
            "ASSIGN" if !u1 => { let p = self.uso_cv(o.c1); if p == Pista::Otro { Pista::Cont } else { p } }
            "ASSIGN_OP" if !u1 => Pista::Num,
            "OP_DATA" => { let q = &self.f.ops[k - 1]; if self.n(k - 1) == "ASSIGN_DIM" && q.t2 != 0 && !self.clave_ent(q) || self.modo > 1 { Pista::Otro } else { Pista::Num } }   // guardar un valor no dice de que tipo es: numero, hasta que se vea que no
            "SEND_VAL" | "SEND_VAR" | "SEND_VAL_EX" | "SEND_VAR_EX" => {
                let mut p = 0;
                for j in (0..k).rev() {
                    let m = self.n(j);
                    if m.starts_with("DO_") { p += 1 }
                    else if m.starts_with("INIT_") && m.contains("CALL") {
                        if p == 0 { return match self.nombre(j).as_ref().map(|x| if self.puras.contains_key(&x.0) { x.0.as_str() } else { x.1.as_str() }) { Some("ord") => Pista::Letra, Some(x) if intrinseca(x) || self.puras.contains_key(x) => Pista::Num, _ => Pista::Otro } }
                        p -= 1
                    }
                }
                Pista::Otro
            }
            "FRAMELESS_ICALL_2" => if self.f.sin_marco.contains_key(&k) { Pista::Num } else { Pista::Otro },
            _ => Pista::Otro,
        }
    }
    fn pista_lit(&self, x: i64) -> Pista { match &self.f.lits[x as usize] { Lit::Txt(v) => if v.len() == 1 { Pista::Letra } else { Pista::Otro }, Lit::Ent(_) | Lit::Dec(_) => Pista::Num, _ => Pista::Otro } }
    /// La clave de esta lectura o escritura puede ser un entero.
    fn clave_ent(&self, o: &Op) -> bool { if o.t2 == K { matches!(self.f.lits[o.o2 as usize], Lit::Ent(_)) } else { o.t2 != 0 } }
    /// La clave es un texto fijo: $x['precio'].
    fn clave_txt(&self, o: &Op) -> bool { o.t2 == K && matches!(self.f.lits[o.o2 as usize], Lit::Txt(_)) }
    /// Una clave que no es un numero en un registro: un texto fijo («s») o, en el modo 4, lo que haya en memoria, entero o texto («z»). Da el final del nombre de la rutina y la clave.
    fn clave(&self, i: usize, o: &Op, e: &Est, c: &mut String) -> Option<(char, String)> {
        if self.clave_txt(o) { return Some(('s', format!("K({i},{})", o.c2))) }
        if self.modo != 4 || o.t2 == K || o.t2 == 0 || !enmem(e[sl(o.c2)].t) { return None }
        let _ = write!(c, "zval *kz = {}; if (UNEXPECTED(Z_TYPE_P(kz) != IS_LONG) && UNEXPECTED(Z_TYPE_P(kz) != IS_STRING)) goto @S; ", Self::sitio(e[sl(o.c2)].t, o.c2)); Some(('z', "kz".into()))
    }
    /// La clave era un temporal en memoria: ya se ha usado.
    fn suelta_clave(&self, o: &Op, e: &Est, k: &Option<(char, String)>) -> String { if matches!(k, Some(('z', _))) && temp(o.t2) && e[sl(o.c2)].t == M { format!("zval_ptr_dtor_nogc(V({})); ", o.c2) } else { String::new() } }
    /// Declara q, puntero al elemento. En una variable no hace falta vista: se va a la tabla.
    fn elem_txt(&self, k: &(char, String), o: &Op, e: &Est) -> Option<String> { if o.t1 == K { return None } let t = e[sl(o.c1)].t; if !(matches!(t, P | F) || (matches!(t, M | A) && (o.t1 == CV || self.n_de(o) == "FETCH_LIST_R"))) { return None } Some(format!("zval *q = r_elem_{}({}, {}); ", k.0, Self::sitio(t, o.c1), k.1)) }
    fn n_de(&self, o: &Op) -> &str { self.e.n(o) }
    /// Declara q, puntero a una propiedad estatica que PHP ya encontro (NULL si no). `static::` no: su clase cambia de una llamada a otra.
    fn estatica(&self, i: usize, o: &Op, ca: u32) -> Option<String> {
        if o.t1 != K || (o.t2 != K && o.t2 != 0) { return None }
        Some(format!("zval *q = {}CACHE({ca} + 8); ", if o.t2 == K { String::new() } else { format!("(B[{i}].op2.num & 15) == ZEND_FETCH_CLASS_STATIC ? NULL : (zval *) ") }))
    }
    /// Declara `nom`, el trozo de texto que hay en un operando: un texto, un entero o una letra.
    fn trozo(&self, i: usize, nom: &str, t: u32, idx: i64, c: i64, e: &Est, s: &mut String) -> Option<()> {
        if t == K { if !matches!(self.f.lits[idx as usize], Lit::Txt(_)) { return None } let _ = write!(s, "tro {nom}; tro_z(&{nom}, K({i},{c})); "); return Some(()) }
        let ty = e[sl(c)].t;
        let _ = match ty {
            M | A | P | F => write!(s, "tro {nom}; if (UNEXPECTED(!tro_z(&{nom}, {}))) goto @S; ", Self::sitio(ty, c)),
            L => write!(s, "tro {nom}; tro_l(&{nom}, l{c}); "), C => write!(s, "tro {nom}; tro_c(&{nom}, l{c}); "),
            T => write!(s, "tro {nom}; if (t{c}.t == IS_LONG) tro_l(&{nom}, t{c}.l); else if (t{c}.t == UNA) tro_c(&{nom}, t{c}.l); else goto @S; "),
            _ => return None,
        };
        Some(())
    }
    /// La variable se pasa a strlen(): casi seguro es un texto.
    fn es_texto(&self, off: i64) -> bool { (0..self.f.ops.len()).any(|j| self.n(j) == "STRLEN" && self.f.ops[j].t1 == CV && self.f.ops[j].c1 == off) }
    fn uso_cv_o(&self, o: &Op) -> Pista { if o.t1 == CV { self.uso_cv(o.c1) } else { Pista::Otro } }
    fn uso_cv(&self, off: i64) -> Pista {
        if let Some(p) = self.usos.borrow().get(&off) { return *p }
        self.usos.borrow_mut().insert(off, Pista::Otro);   // variables que se copian en circulo
        let p = self.busca_uso(off); self.usos.borrow_mut().insert(off, p); p
    }
    fn busca_uso(&self, off: i64) -> Pista {
        let mut p = Pista::Otro;
        for (k, o) in self.f.ops.iter().enumerate() {
            let n = self.n(k); let (u1, u2) = (o.t1 == CV && o.c1 == off, o.t2 == CV && o.c2 == off);
            if (!u1 && !u2) || matches!(n, "ASSIGN" | "FE_FETCH_R" | "RETURN" | "ECHO") { continue }
            if u1 && (n.starts_with("FETCH_DIM") || n.starts_with("ASSIGN_DIM") || n.starts_with("FETCH_OBJ") || n.starts_with("ASSIGN_OBJ") || matches!(n, "INIT_METHOD_CALL" | "FE_RESET_R" | "COUNT" | "STRLEN" | "UNSET_DIM")) { return Pista::Cont }
            let q = match n {
                "IS_IDENTICAL" | "IS_NOT_IDENTICAL" | "IS_EQUAL" | "IS_NOT_EQUAL" | "CASE" | "CASE_STRICT" => { let (t, x) = if u1 { (o.t2, o.o2) } else { (o.t1, o.o1) }; if t == K { self.pista_lit(x) } else { Pista::Otro } }
                "ASSIGN_OP" => if o.ext != 8 { Pista::Num } else { Pista::Otro },
                "OP_DATA" => if self.modo > 1 { Pista::Otro } else { Pista::Num },
                _ => self.uso(k, u1),
            };
            if q == Pista::Letra { return q }
            if q == Pista::Num { p = q }
        }
        p
    }
    /// Nombre de la funcion que se llama y, dentro de un espacio de nombres, el de la global que se usa si esa no existe.
    fn nombre(&self, i: usize) -> Option<(String, String)> {
        let o = &self.f.ops[i]; let t = |k: i64| match self.f.lits.get(k as usize) { Some(Lit::Txt(v)) => Some(String::from_utf8_lossy(v).to_lowercase()), _ => None };
        let d = match self.n(i) {
            "INIT_FCALL" | "INIT_FCALL_BY_NAME" => 0, "INIT_NS_FCALL_BY_NAME" => 2,
            // Un metodo: el de la propia clase o la que se nombra; si no, el unico que se llame asi. Es una apuesta: antes de llamar se comprueba que es el que encontro PHP.
            "INIT_METHOD_CALL" | "INIT_STATIC_METHOD_CALL" if o.t2 == K => {
                let m = t(o.o2)?; let cl = if o.t1 == K { if self.n(i) == "INIT_METHOD_CALL" { return None } t(o.o1)? } else { if o.t1 == 0 && self.n(i) != "INIT_METHOD_CALL" && o.c1 & 15 != 1 { return None } self.f.nombre.split("::").next()?.to_lowercase() };
                let k = format!("{cl}::{m}"); let unico = format!("::{m}"); let k = if !self.puras.contains_key(&k) && !self.puras.contains_key(&format!("{k}#d")) && self.f.nombre.to_lowercase() != k { unico } else { k };
                return Some((k, String::new()));
            }
            _ => return None,
        };
        Some((t(o.o2)?, t(o.o2 + d)?))
    }

    /// Operacion sobre a y b ya declaradas: (tipo, preparacion, expresion).
    fn arit(&self, n: &str, ta: Ty, tb: Ty) -> Option<(Ty, String, String)> {
        let ok = |t| entero(t) || matches!(t, D | T);
        if !ok(ta) || !ok(tb) { return None }
        // Dos enteros, tambien si vienen con su tipo al lado.
        let ent2 = || -> Option<(String, &str, &str)> {
            if ta == D || tb == D { return None }
            let mut p = String::new();
            for (t, v) in [(ta, "a"), (tb, "b")] { if t == T { let _ = write!(p, "if (UNEXPECTED({v}.t != IS_LONG)) goto @F; "); } }
            Some((p, if ta == T { "a.l" } else { "a" }, if tb == T { "b.l" } else { "b" }))
        };
        let dec = |t: Ty, v: &str| if t == T { format!("DE({v})") } else { format!("(double) {v}") };
        let num = || -> String { [(ta, "a"), (tb, "b")].iter().filter(|x| x.0 == T).map(|x| format!("if (UNEXPECTED(!NUMERO({}))) goto @F; ", x.1)).collect() };
        let junto = |t: Ty, v: &str| opn(if t == T { T } else { L }, v);
        match n {
            "ADD" | "SUB" | "MUL" => {
                let (f, c) = match n { "ADD" => ("add", "+"), "SUB" => ("sub", "-"), _ => ("mul", "*") };
                if entero(ta) && entero(tb) {
                    if self.modo < 3 { return Some((L, format!("zend_long z; if (UNEXPECTED(__builtin_s{f}l_overflow(a, b, &z))) goto @O; "), "z".into())) }
                    return Some((T, format!("zend_long z; opn r; if (UNEXPECTED(__builtin_s{f}l_overflow(a, b, &z))) r = KDd((double) a {c} (double) b); else r = KL(z); "), "r".into()));
                }
                if ta == D || tb == D { return Some((D, num(), format!("{} {c} {}", dec(ta, "a"), dec(tb, "b")))) }
                Some((T, format!("opn r; if (UNEXPECTED(!t_{f}({}, {}, &r))) goto @F; ", junto(ta, "a"), junto(tb, "b")), "r".into()))
            }
            "MOD" => { let (p, a, b) = ent2()?; Some((L, format!("{p}if (UNEXPECTED((zend_ulong) {b} + 1 <= 1)) goto @S; "), format!("resto({a}, {b})"))) }
            "SL" | "SR" => { let (p, a, b) = ent2()?; Some((L, format!("{p}if (UNEXPECTED((zend_ulong) {b} >= 64)) goto @S; "), if n == "SL" { format!("(zend_long) ((zend_ulong) {a} << {b})") } else { format!("{a} >> {b}") })) }
            "BW_AND" | "BW_OR" | "BW_XOR" => { let (p, a, b) = ent2()?; Some((L, p, format!("{a} {} {b}", match n { "BW_AND" => "&", "BW_OR" => "|", _ => "^" }))) }
            "DIV" => {
                if ta == D || tb == D { return Some((D, format!("{}double y = {}; if (UNEXPECTED(y == 0)) goto @S; ", num(), dec(tb, "b")), format!("{} / y", dec(ta, "a")))) }
                Some((T, format!("opn r; if (UNEXPECTED(!t_div({}, {}, &r))) goto @F; ", junto(ta, "a"), junto(tb, "b")), "r".into()))
            }
            "POW" if ta == D || tb == D => Some((D, num(), format!("pow({}, {})", dec(ta, "a"), dec(tb, "b")))),
            _ => None,
        }
    }
    fn verdad(&self, t: Ty) -> Option<(String, String)> {
        Some(match t {
            L => (String::new(), "a != 0".into()),
            D => ("if (UNEXPECTED(a != a)) goto @F; ".into(), "a != 0".into()),
            B => (String::new(), "a".into()),
            Z => (String::new(), "0".into()),
            C => (String::new(), "a != '0'".into()),
            T => ("int q = t_verdad(a); if (UNEXPECTED(q < 0)) goto @F; ".into(), "q".into()),
            _ => return None,
        })
    }
    /// Si es cierto un valor en memoria.
    fn cierto(&self, i: usize, o: &Op, e: &Est) -> (String, String) {
        (format!("int q = {}; if (UNEXPECTED(q < 0)) goto {}; ", match self.quieto(o.t1, o.c1, e) { Some(z) => format!("verdad_z({z})"), None => format!("r_verdad_t({})", o.c1) }, self.q(i)), "q".into())
    }
    /// Un resultado logico: a su hueco, o salta si va unido al JMPZ/JMPNZ siguiente.
    fn cond(&self, i: usize, o: &Op, mut e: Est, pre: String, x: &str) -> Paso {
        if o.tr & 0x30 != 0 {
            let d = self.e.saltos(i + 1)[0]; let (si, no) = if o.tr & 0x10 != 0 { (i + 2, d) } else { (d, i + 2) };
            return (format!("{}{pre}if ({x}) goto @0; goto @1;", if d <= i { "if (INTERRUMPE()) goto @S; " } else { "" }), vec![Sal { a: si, e: e.clone(), pre: String::new() }, Sal { a: no, e, pre: String::new() }]);
        }
        let p = self.pon(&mut e, o.res as i64, B, &format!("({x}) != 0"));
        self.sigue(i + 1, format!("{pre}{p}"), e)
    }
    /// isset() o empty() de lo que hay en q, que existe.
    fn vacio(&self, i: usize, o: &Op, e: Est, mut c: String) -> Paso {
        if o.ext & 1 == 0 { return self.cond(i, o, e, c, "Z_TYPE_P(DER(q)) > IS_NULL") }
        c.push_str("q = DER(q); if (UNEXPECTED(Z_TYPE_P(q) == IS_OBJECT) || (Z_TYPE_P(q) == IS_DOUBLE && UNEXPECTED(Z_DVAL_P(q) != Z_DVAL_P(q)))) goto @S; "); self.cond(i, o, e, c, "Z_TYPE_P(q) == IS_LONG ? !Z_LVAL_P(q) : !zend_is_true(q)")
    }
    /// Comparar sin saber de que tipo es: con null, true, false o un texto fijos, o dos valores que estan en memoria. -1: que lo haga PHP.
    fn iguales(&self, i: usize, o: &Op, e: &Est, estricto: bool) -> Option<String> {
        let caso = self.n(i).starts_with("CASE");   // no gasta el primer operando
        for (t, x, cx, t2, c2) in [(o.t1, o.o1, o.c1, o.t2, o.c2), (o.t2, o.o2, o.c2, o.t1, o.c1)] {
            if t != K { continue }
            if t2 == K || !enmem(e[sl(c2)].t) { return None }
            let z = if caso && c2 == o.c1 && t2 == o.t1 { Some(Self::sitio(e[sl(c2)].t, c2)) } else { self.quieto(t2, c2, e) };
            return match (&self.f.lits[x as usize], z) {
                (Lit::Otro(k @ 1..=3), Some(z)) if estricto => Some(format!("({{ int t = Z_TYPE_P({z}); t == IS_UNDEF ? -1 : t == {k}; }})")),
                (Lit::Otro(k @ 1..=3), None) if estricto => Some(format!("r_tipo_t({c2}, {}u)", 1 << k)),
                (Lit::Txt(v), Some(z)) if estricto => Some(if v.is_empty() { format!("({{ zval *z = {z}; Z_TYPE_P(z) == IS_STRING ? !Z_STRLEN_P(z) : Z_TYPE_P(z) == IS_UNDEF ? -1 : 0; }})") } else { format!("es_txt({z}, Z_STRVAL_P(K({i},{cx})), {})", v.len()) }),
                (Lit::Txt(_), Some(z)) => Some(format!("r_igual({z}, K({i},{cx}), 0)")),
                (Lit::Txt(_), None) => Some(format!("{}(V({c2}), K({i},{cx}), 1)", if estricto { "r_ident" } else { "r_igual" })),
                (Lit::Ent(k), Some(z)) if estricto && *k != i64::MIN && matches!(e[sl(c2)].t, P | F) => Some(format!("es_ent({z}, {k}L)")),
                _ => None,
            };
        }
        let (a, b) = (if caso && enmem(e[sl(o.c1)].t) { Self::sitio(e[sl(o.c1)].t, o.c1) } else { self.quieto(o.t1, o.c1, e)? }, self.quieto(o.t2, o.c2, e)?);
        for (t, c) in [(o.t1, o.c1), (o.t2, o.c2)] { if t == CV && e[sl(c)].t == M && self.uso_cv(c) == Pista::Num { return None } }
        Some(format!("({{ zval *z1 = {a}, *z2 = {b}; Z_TYPE_P(z1) == IS_LONG && Z_TYPE_P(z2) == IS_LONG ? Z_LVAL_P(z1) == Z_LVAL_P(z2) : {}(z1, z2, 0); }})", if estricto { "r_ident" } else { "r_igual" }))
    }
    fn sigue(&self, a: usize, c: String, e: Est) -> Paso { (format!("{c}goto @0;"), vec![Sal { a, e, pre: String::new() }]) }
    /// Declara q, puntero al elemento k de lo que hay en el operando contenedor (NULL si no esta).
    fn elem(&self, t1: u32, c1: i64, e: &Est) -> Option<String> {
        match e[sl(c1)].t {
            A if t1 == CV => Some(format!("zval *q = EXPECTED((zend_ulong) k < n{c1}) ? k{c1} + k : r_elem(V({c1}), k); if (q && UNEXPECTED(Z_TYPE_P(q) == IS_UNDEF)) q = NULL; ")),
            P | F => Some(format!("zval *q = elem({}, k); ", Self::sitio(e[sl(c1)].t, c1))),
            M if t1 == CV => { self.garr.borrow_mut().insert(sl(c1)); None }
            _ => None,
        }
    }
    /// Una propiedad se da para escribir sin separar su tabla: a los valores prestados no les estorba hasta que se escribe.
    fn hay_w(&self, e: &Est, menos: i64) -> bool { e.iter().enumerate().any(|(s, r)| r.t == W && of(s) as i64 != menos) }
    fn hay_punteros(&self, e: &Est, menos: i64) -> bool { e.iter().enumerate().any(|(s, r)| matches!(r.t, P | W) && of(s) as i64 != menos) }
    /// Declara q, puntero al elemento k que se va a cambiar (con la tabla ya propia).
    fn elem_w(&self, i: usize, o: &Op, e: &Est) -> Option<String> {
        match e[sl(o.c1)].t {
            A if o.t1 == CV => Some(format!("zval *q; if (EXPECTED((zend_ulong) k < w{0})) q = k{0} + k; else {{ X->opline = B + {i}; q = r_elem_w(DER(V({0})), k); {1}}} if (UNEXPECTED(!q) || UNEXPECTED(Z_TYPE_P(q) == IS_UNDEF) || UNEXPECTED(Z_ISREF_P(q))) goto @S; ", o.c1, self.vistas(e))),
            W => Some(format!("X->opline = B + {i}; zval *q = r_elem_w(p{}, k); if (UNEXPECTED(!q)) goto @S; ", o.c1)),
            M if o.t1 == CV => { self.garr.borrow_mut().insert(sl(o.c1)); None }
            _ => None,
        }
    }
    fn elem_ws(&self, i: usize, k: &(char, String), o: &Op, e: &Est) -> Option<String> {
        let t = e[sl(o.c1)].t; let z = match t { W => format!("p{}", o.c1), M | A if o.t1 == CV => format!("DER(V({}))", o.c1), _ => return None };
        Some(format!("X->opline = B + {i}; zval *q = r_elem_w{}({z}, {}); {}if (UNEXPECTED(!q)) goto @S; ", k.0, k.1, self.vistas(e)))
    }
    fn objeto(&self, o: &Op, e: &Est) -> Option<String> { match o.t1 { 0 => Some("Z_OBJ(X->This)".into()), K => None, t => match e[sl(o.c1)].t { M if t == CV => Some(format!("obj_de(V({}))", o.c1)), P | F => Some(format!("obj_de(p{})", o.c1)), _ => None } } }

    // ---- valores enteros (textos, tablas, objetos) sin salir de aqui ----
    /// Donde seguir si lo rapido no puede: la misma instruccion hecha por el codigo de siempre, sin abandonar lo demas. En el codigo suelto de un archivo, que perderia todos los registros, se abandona.
    fn q(&self, i: usize) -> String { if self.prin { "@S".into() } else { format!("Q{}_{i}", self.modo) } }
    fn o_fuera(&self, i: usize, e0: &Est, p: Paso) -> Paso {
        let l = format!("Q{}_{i}", self.modo); let (mut c, mut s) = p; if !c.contains(&format!("goto {l};")) { return (c, s) }
        let (mut c2, s2) = self.fuera(i, e0); let k0 = s.len();
        for k in (0..s2.len()).rev() { c2 = c2.replace(&format!("goto @{k};"), &format!("goto @{};", k + k0)); }
        s.extend(s2); let _ = write!(c, "\n\t{l}: {{ {c2} }}"); (c, s)
    }
    /// Declara `n`, una copia propia del valor de un operando. Da como deshacerla y si ahora lo comparten dos.
    fn valor(&self, i: usize, t: u32, idx: i64, c: i64, e: &Est, s: &mut String) -> Option<(&'static str, bool)> {
        if t == 0 { return None }
        if t == K { let _ = write!(s, "zval n; ZVAL_COPY(&n, K({i},{c})); "); return Some(("quita(&n); ", false)) }
        let ty = e[sl(c)].t; let q = self.q(i);
        match ty {
            N | W => return None,
            M if temp(t) => { let _ = write!(s, "zval n; if (UNEXPECTED(Z_ISREF_P(V({c})))) goto {q}; ZVAL_COPY_VALUE(&n, V({c})); "); }
            M | A | P | F => { let _ = write!(s, "zval n, *n_ = {}; if (UNEXPECTED(Z_TYPE_P(n_) == IS_UNDEF)) goto {q}; ZVAL_COPY(&n, n_); ", Self::sitio(ty, c)); return Some(("quita(&n); ", true)) }
            _ => { let mut p = String::new(); let u = self.toma("n0", t, idx, c, e, &mut p)?; let _ = write!(s, "{p}{}zval n; {} ", if u == T { format!("if (UNEXPECTED(n0.t == IS_UNDEF)) goto {q}; ") } else { String::new() }, escribe("&n", u, "n0")); }
        }
        Some(("", false))
    }
    /// Una tabla que ahora es tambien de otro ya no se puede cambiar en su sitio.
    fn compartida(&self, si: bool, e: &Est) -> String { if si && e.iter().any(|r| r.t == A) { format!("if (Z_TYPE(n) == IS_ARRAY) {{ {}}} ", self.vistas(e)) } else { String::new() } }
    /// Soltar algo que no es un texto puede ejecutar PHP (un destructor): solo si nada de lo que hay en registros puede cambiar por ello.
    fn puede_tirar(&self, e: &Est) -> bool { !self.prin && !self.hay_punteros(e, -1) }
    /// Suelta `g`, lo que habia en un sitio que ya tiene su valor nuevo. `e`: el estado despues.
    fn tira(&self, i: usize, e: &Est, raiz: bool) -> String {
        if !self.puede_tirar(e) { return "if (Z_REFCOUNTED(g)) zend_string_release_ex(Z_STR(g), 0); ".into() }
        format!("if (Z_REFCOUNTED(g)) {{ if (EXPECTED(Z_TYPE(g) == IS_STRING)) zend_string_release_ex(Z_STR(g), 0); else {{ X->opline = B + {i}; {}r_tira(&g, {}); if (UNEXPECTED(EG(exception))) {{ opline = X->opline; return; }} {}}} }} ", self.guarda_todo(e), raiz as u8, self.vistas(e))
    }
    /// Antes de tocar nada: si lo que hay en `d` no se puede soltar aqui, a `falla`.
    fn mira(&self, e: &Est, d: &str, falla: &str) -> String { if self.puede_tirar(e) { String::new() } else { format!("if (UNEXPECTED(Z_REFCOUNTED_P({d})) && UNEXPECTED(Z_TYPE_P({d}) != IS_STRING)) goto {falla}; ") } }
    /// El resultado r queda en el marco. Da lo que hay que hacer despues de escribirlo.
    fn en_marco(&self, e: &mut Est, r: i64) -> String { if sl(r) < self.f.last_var as usize && self.garr.borrow().contains(&sl(r)) { e[sl(r)] = Ra { t: A, l: true }; Self::vista(r as usize) } else { e[sl(r)] = MEM; String::new() } }
    /// Un operando en memoria que aqui no se gasta.
    fn quieto(&self, t: u32, c: i64, e: &Est) -> Option<String> { if t == K || t == 0 { return None } let ty = e[sl(c)].t; if enmem(ty) && !(temp(t) && ty == M) { Some(Self::sitio(ty, c)) } else { None } }

    /// La instruccion i en registros, o None.
    fn nativo(&self, i: usize, e0: &Est) -> Option<Paso> { let p = self.nativo0(i, e0)?; self.olvidado(i, &p); Some(self.o_fuera(i, e0, p)) }
    /// Con OPMELT_DIAG: un temporal que PHP da por gastado tiene que quedar como memoria; si no, al salir de los registros se copiaria y nadie lo soltaria.
    fn olvidado(&self, i: usize, p: &Paso) {
        if std::env::var_os("OPMELT_DIAG").is_none() { return }
        let o = &self.f.ops[i]; let n = self.n(i);
        let d = self.f.ops.get(i + 1).filter(|_| i + 1 < self.f.ops.len() && self.n(i + 1) == "OP_DATA").unwrap_or(o);
        for (t, c, sigue) in [(d.t1, d.c1, std::ptr::eq(d, o)), (o.t1, o.c1, matches!(n, "FETCH_LIST_R" | "FE_FETCH_R" | "SWITCH_LONG" | "SWITCH_STRING" | "MATCH" | "CASE" | "CASE_STRICT" | "ROPE_ADD" | "COPY_TMP")), (o.t2, o.c2, n == "FE_FETCH_R")] {
            if temp(t) && !sigue && !(o.tr & 14 != 0 && o.res as i64 == c) { for s in &p.1 { if matches!(s.e[sl(c)].t, P | W | F) { eprintln!("OLVIDADO {n} {i} temporal {c} en {}", self.e.id); break } } }
        }
    }
    fn nativo0(&self, i: usize, e0: &Est) -> Option<Paso> {
        let o = &self.f.ops[i]; let n = self.n(i); let mut e = e0.clone(); let mut c = String::new(); let res = o.tr & 14 != 0; let r = o.res as i64; let mem = self.pura.is_none();
        if i + 1 >= self.f.ops.len() && n != "RETURN" { return None }
        let (ta, tb);
        match n {
            "NOP" => return Some(self.sigue(i + 1, c, e)),
            "JMP" => { let d = self.e.saltos(i)[0]; if d <= i { c.push_str("if (INTERRUMPE()) goto @S; "); } return Some(self.sigue(d, c, e)) }
            "JMPZ" | "JMPNZ" | "JMPZ_EX" | "JMPNZ_EX" => {
                if o.t1 == K { return None }
                let (p, x) = if enmem(e[sl(o.c1)].t) { if !mem { return None } self.cierto(i, o, &e) } else { ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; self.verdad(ta)? }; self.mata(o, &mut e);
                let d = self.e.saltos(i)[0]; let (si, no) = if n.starts_with("JMPZ") { (i + 1, d) } else { (d, i + 1) };
                if d <= i { c.push_str("if (INTERRUMPE()) goto @S; "); }
                c.push_str(&p);
                if n.ends_with("EX") { let q = self.pon(&mut e, r, B, &format!("({x}) != 0")); c.push_str(&q); let _ = write!(c, "if (l{r}) goto @0; goto @1;"); } else { let _ = write!(c, "if ({x}) goto @0; goto @1;"); }
                return Some((c, vec![Sal { a: si, e: e.clone(), pre: String::new() }, Sal { a: no, e, pre: String::new() }]));
            }
            "BOOL" | "BOOL_NOT" => {
                if o.t1 == K { return None }
                let (p, x) = if enmem(e[sl(o.c1)].t) { if !mem { return None } self.cierto(i, o, &e) } else { ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; self.verdad(ta)? }; c.push_str(&p); self.mata(o, &mut e);
                let q = self.pon(&mut e, r, B, &if n == "BOOL" { format!("({x}) != 0") } else { format!("!({x})") }); c.push_str(&q);
            }
            "ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "SL" | "SR" | "BW_AND" | "BW_OR" | "BW_XOR" | "POW" => {
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?;
                let (t, p, x) = self.arit(n, ta, tb)?; self.mata(o, &mut e); c.push_str(&p); let q = self.pon(&mut e, r, t, &x); c.push_str(&q);
            }
            "BW_NOT" => { self.ent("a", o.t1, o.o1, o.c1, &e, &mut c)?; self.mata(o, &mut e); let q = self.pon(&mut e, r, L, "~a"); c.push_str(&q); }
            "CAST" if o.ext == 4 || o.ext == 5 => {
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; self.mata(o, &mut e);
                let (t, x) = if o.ext == 5 {
                    match ta { L | B | Z => (D, "(double) a"), D => (D, "a"), T => { c.push_str("if (UNEXPECTED(!NUMERO(a))) goto @F; "); (D, "DE(a)") } _ => return None }
                } else {
                    match ta {
                        L | B | Z => (L, "a"), C => (L, "a >= '0' && a <= '9' ? a - '0' : 0"),
                        D => { c.push_str("if (UNEXPECTED(a != a) || UNEXPECTED(!ZEND_DOUBLE_FITS_LONG(a))) goto @S; "); (L, "(zend_long) a") }
                        T => { c.push_str("if (UNEXPECTED(!NUMERO(a)) || UNEXPECTED(a.t == IS_DOUBLE && (DBL(a) != DBL(a) || !ZEND_DOUBLE_FITS_LONG(DBL(a))))) goto @F; "); (L, "a.t == IS_LONG ? a.l : (zend_long) DBL(a)") }
                        _ => return None,
                    }
                };
                let q = self.pon(&mut e, r, t, x); c.push_str(&q);
            }
            "IS_SMALLER" | "IS_SMALLER_OR_EQUAL" => {
                let op = if n == "IS_SMALLER" { "<" } else { "<=" };
                for (t, x, t2, c2, al) in [(o.t1, o.o1, o.t2, o.c2, false), (o.t2, o.o2, o.t1, o.c1, true)] {   // con una letra fija, lo de memoria sera otra letra
                    if t != K || !mem || self.pista_lit(x) != Pista::Letra { continue }
                    if let (Some(z), Lit::Txt(v)) = (self.quieto(t2, c2, &e), &self.f.lits[x as usize]) { let _ = write!(c, "zval *z = {z}; if (UNEXPECTED(!una_letra(z))) goto {}; zend_long a = (uint8_t) Z_STRVAL_P(z)[0]; ", self.q(i)); self.mata(o, &mut e); return Some(self.cond(i, o, e, c, &if al { format!("a {op} {}", v[0]) } else { format!("{} {op} a", v[0]) })) }
                }
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?; self.mata(o, &mut e);
                let x = match (ta, tb) {
                    (L, L) | (C, C) => format!("a {op} b"),
                    (L | D, L | D) => format!("(double) a {op} (double) b"),
                    (T, L | D | T | C) | (L | D | C, T) => { let _ = write!(c, "int q = t_menor({}, {}, {}); if (UNEXPECTED(q < 0)) goto @F; ", opn(ta, "a"), opn(tb, "b"), (n != "IS_SMALLER") as u8); "q".into() }
                    _ => return None,
                };
                return Some(self.cond(i, o, e, c, &x));
            }
            "SPACESHIP" => {
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?; self.mata(o, &mut e);
                let x = match (ta, tb) { (L, L) => "a < b ? -1 : a > b", (L | D, L | D) => "(double) a == (double) b ? 0 : (double) a < (double) b ? -1 : 1", _ => return None };
                let q = self.pon(&mut e, r, L, x); c.push_str(&q);
            }
            "IS_IDENTICAL" | "IS_NOT_IDENTICAL" | "CASE_STRICT" | "IS_EQUAL" | "IS_NOT_EQUAL" | "CASE" => {
                let estricto = !matches!(n, "IS_EQUAL" | "IS_NOT_EQUAL" | "CASE"); let no = n.contains("_NOT_");
                if mem { if let Some(x) = self.iguales(i, o, &e, estricto) { if !n.starts_with("CASE") { self.mata(o, &mut e); } else if temp(o.t2) { e[sl(o.c2)] = MEM } let _ = write!(c, "int q = {x}; if (UNEXPECTED(q < 0)) goto {}; ", self.q(i)); return Some(self.cond(i, o, e, c, if no { "!q" } else { "q" })) } }
                for (t, x, t2, c2) in [(o.t1, o.o1, o.t2, o.c2), (o.t2, o.o2, o.t1, o.c1)] {
                    if t != K || t2 == K { continue }
                    // Con null, true, false o un texto, lo que hay en memoria no tiene por que ser un numero.
                    if enmem(e[sl(c2)].t) && !matches!(self.f.lits[x as usize], Lit::Ent(_) | Lit::Dec(_)) { return None }
                    if let (C, Lit::Txt(v), true) = (e[sl(c2)].t, &self.f.lits[x as usize], estricto) { if v.len() != 1 { if n != "CASE_STRICT" { self.mata(o, &mut e); } return Some(self.cond(i, o, e, c, if no { "1" } else { "0" })) } }
                }
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?;
                if !n.starts_with("CASE") { self.mata(o, &mut e); } else if temp(o.t2) { e[sl(o.c2)] = MEM }
                let x: String = if estricto {
                    if ta == T || tb == T { let _ = write!(c, "int q = t_ident({}, {}); if (UNEXPECTED(q < 0)) goto @F; ", opn(ta, "a"), opn(tb, "b")); "q".into() }
                    else if ta != tb { "0".into() } else if ta == Z { "1".into() } else { "a == b".into() }
                } else {
                    match (ta, tb) {
                        (L, L) | (C, C) | (B, B) => "a == b".into(), (L | D, L | D) => "(double) a == (double) b".into(),
                        (T, T | L | D) | (L | D, T) => { let _ = write!(c, "int q = t_igual({}, {}); if (UNEXPECTED(q < 0)) goto @F; ", opn(ta, "a"), opn(tb, "b")); "q".into() }
                        _ => return None,
                    }
                };
                return Some(self.cond(i, o, e, c, &if no { format!("!({x})") } else { x }));
            }
            "TYPE_CHECK" => {
                if o.t1 == K || e[sl(o.c1)].t == N { return None }
                if enmem(e[sl(o.c1)].t) {
                    if !mem { return None }
                    let x = match self.quieto(o.t1, o.c1, &e) { Some(z) => format!("({{ int t = Z_TYPE_P({z}); t == IS_UNDEF || t >= IS_RESOURCE ? -1 : ({}u >> t) & 1; }})", o.ext), None => format!("r_tipo_t({}, {}u)", o.c1, o.ext) };
                    self.mata(o, &mut e); let _ = write!(c, "int q = {x}; if (UNEXPECTED(q < 0)) goto {}; ", self.q(i)); return Some(self.cond(i, o, e, c, "q"));
                }
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; self.mata(o, &mut e);
                if ta == T { c.push_str("if (UNEXPECTED(a.t == IS_UNDEF)) goto @F; "); }
                let x = format!("({}u >> {}) & 1", o.ext, codigo(ta, "a")); return Some(self.cond(i, o, e, c, &x));
            }
            "ISSET_ISEMPTY_CV" if o.ext & 1 == 0 => { let x = match e[sl(o.c1)].t { N | Z => "0".into(), L | D | B | C => "1".into(), T => format!("t{}.t > IS_NULL", o.c1), t if enmem(t) && mem => format!("Z_TYPE_P({}) > IS_NULL", Self::sitio(t, o.c1)), _ => return None }; return Some(self.cond(i, o, e, c, &x)) }
            "PRE_INC" | "PRE_DEC" | "POST_INC" | "POST_DEC" => {
                let (op, lim, f) = if n.ends_with("INC") { ("+", "ZEND_LONG_MAX", "add") } else { ("-", "ZEND_LONG_MIN", "sub") }; let pre = n.starts_with("PRE");
                if o.t1 != CV {
                    if e[sl(o.c1)].t != W || self.hay_punteros(&e, o.c1) { return None }
                    ta = self.lee("a", &format!("p{}", o.c1), self.u(), &mut c); self.mata(o, &mut e);
                    let x = match ta {
                        L => { let _ = write!(c, "if (UNEXPECTED(a == {lim})) goto @O; ZVAL_LONG(a_, a {op} 1); "); format!("a {op} 1") }
                        D => { let _ = write!(c, "ZVAL_DOUBLE(a_, a {op} 1.0); "); format!("a {op} 1.0") }
                        _ => { let _ = write!(c, "opn z; if (UNEXPECTED(!t_{f}(a, KL(1), &z))) goto @F; esc_t(p{}, z); ", o.c1); "z".into() }
                    };
                    if res { let q = self.pon(&mut e, r, ta, if pre { &x } else { "a" }); c.push_str(&q); }
                    return Some(self.sigue(i + 1, c, e));
                }
                let v = o.c1; let t = e[sl(v)].t;
                if matches!(t, M | A | F) { self.gnum.borrow_mut().insert(sl(v)); return None }
                let (nt, x) = match t {
                    L if self.modo < 3 => { let _ = write!(c, "zend_long a = l{v}; if (UNEXPECTED(a == {lim})) goto @O; "); (L, format!("a {op} 1")) }
                    L => { let _ = write!(c, "zend_long a = l{v}; opn z; t_{f}(KL(a), KL(1), &z); "); (T, "z".into()) }
                    D => { let _ = write!(c, "double a = d{v}; "); (D, format!("a {op} 1.0")) }
                    T => { let _ = write!(c, "opn a = t{v}, z; if (UNEXPECTED(!t_{f}(a, KL(1), &z))) goto @F; "); (T, "z".into()) }
                    _ => return None,
                };
                let p = self.pon(&mut e, v, nt, &x); c.push_str(&p);
                if res { let q = self.pon(&mut e, r, if pre { nt } else { t }, if pre { &x } else { "a" }); c.push_str(&q); }
            }
            "ASSIGN" if o.t1 == CV => {
                let v = o.c1; let dm = matches!(e[sl(v)].t, M | A | F);
                if o.t2 == CV && e[sl(o.c2)].t == M && self.gnum.borrow().contains(&sl(v)) { self.gnum.borrow_mut().insert(sl(o.c2)); }
                if if o.t2 == K { self.toma("b", K, o.o2, o.c2, &e, &mut String::new()).is_none() } else { enmem(e[sl(o.c2)].t) } {
                    if res || !mem { return None }
                    // Un valor entero, con lo que hubiera antes en la variable soltado despues, como en PHP.
                    let q = self.q(i); let mut d = e.clone(); self.mata(o, &mut d); let ver = self.en_marco(&mut d, v);
                    if dm { let _ = write!(c, "zval *d = V({v}), g; if (UNEXPECTED(Z_ISREF_P(d))) goto {q}; {}", self.mira(&d, "d", &q)); }
                    let (_, dos) = self.valor(i, o.t2, o.o2, o.c2, &e, &mut c)?;
                    if dm { let _ = write!(c, "ZVAL_COPY_VALUE(&g, d); ZVAL_COPY_VALUE(d, &n); {}{}", self.compartida(dos, &d), self.tira(i, &d, true)); } else { let _ = write!(c, "ZVAL_COPY_VALUE(V({v}), &n); {}", self.compartida(dos, &d)); }
                    c.push_str(&ver); return Some(self.sigue(i + 1, c, d));
                }
                if o.t2 != K && matches!(e[sl(o.c2)].t, N | W) { return None }
                tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?;
                if tb == T { c.push_str("if (UNEXPECTED(b.t == IS_UNDEF)) goto @F; "); }
                if dm {
                    if !mem { return None }
                    let mut d = e.clone(); self.mata(o, &mut d); let p = self.pon(&mut d, v, tb, "b");
                    let _ = write!(c, "zval g; ZVAL_UNDEF(&g); if (UNEXPECTED(Z_REFCOUNTED_P(V({v})))) {{ if (UNEXPECTED(Z_ISREF_P(V({v})))) goto @S; {}ZVAL_COPY_VALUE(&g, V({v})); ZVAL_NULL(V({v})); }} {p}", self.mira(&d, &format!("V({v})"), "@S"));
                    if res { let q = self.pon(&mut d, r, tb, "b"); c.push_str(&q); }
                    let t = self.tira(i, &d, true); c.push_str(&t); return Some(self.sigue(i + 1, c, d));
                }
                self.mata(o, &mut e); let p = self.pon(&mut e, o.c1, tb, "b"); c.push_str(&p);
                if res { let q = self.pon(&mut e, r, tb, "b"); c.push_str(&q); }
            }
            "QM_ASSIGN" | "COPY_TMP" => {
                if o.t1 != K && matches!(e[sl(o.c1)].t, N | W) { return None }
                if if o.t1 == K { self.toma("a", K, o.o1, o.c1, &e, &mut String::new()).is_none() } else { enmem(e[sl(o.c1)].t) } {
                    if !mem || n != "QM_ASSIGN" { return None }
                    if temp(o.t1) && temp(o.tr) && e[sl(o.c1)].t == P { self.mata(o, &mut e); e[sl(r)] = Ra { t: P, l: false }; let _ = write!(c, "p{r} = p{}; ", o.c1); return Some(self.sigue(i + 1, c, e)) }
                    let (_, dos) = self.valor(i, o.t1, o.o1, o.c1, &e, &mut c)?; self.mata(o, &mut e); let ver = self.en_marco(&mut e, r); let _ = write!(c, "ZVAL_COPY_VALUE(V({r}), &n); {}{ver}", self.compartida(dos, &e)); return Some(self.sigue(i + 1, c, e));
                }
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?;
                if ta == T && o.t1 == CV { c.push_str("if (UNEXPECTED(a.t == IS_UNDEF)) goto @F; "); }
                if n == "QM_ASSIGN" { self.mata(o, &mut e); }
                let q = self.pon(&mut e, r, ta, "a"); c.push_str(&q);
            }
            "ASSIGN_OP" if o.t1 == CV && o.ext == 8 && !res && mem && matches!(e[sl(o.c1)].t, M | A) => {
                if self.hay_punteros(&e, if temp(o.t2) { o.c2 } else { -1 }) { return None }
                self.trozo(i, "b", o.t2, o.o2, o.c2, &e, &mut c)?; c = c.replace("@S", &self.q(i)); let su = if temp(o.t2) && e[sl(o.c2)].t == M { format!("zval_ptr_dtor_nogc(V({})); ", o.c2) } else { String::new() }; self.mata(o, &mut e);
                let _ = write!(c, "X->opline = B + {i}; if (UNEXPECTED(!r_pega(DER(V({})), b.p, b.n))) goto {}; {su}{}", o.c1, self.q(i), self.vistas(&e));
            }
            "CONCAT" | "FAST_CONCAT" if o.tr & 6 != 0 && mem => {
                self.trozo(i, "a", o.t1, o.o1, o.c1, &e, &mut c)?; self.trozo(i, "b", o.t2, o.o2, o.c2, &e, &mut c)?; c = c.replace("@S", &self.q(i));
                let en = |t: u32, k: i64| if temp(t) && e[sl(k)].t == M { format!("V({k})") } else { "NULL".into() };
                let _ = write!(c, "X->opline = B + {i}; if (UNEXPECTED(!r_une(V({r}), {}, {}, &a, &b))) goto @S; ", en(o.t1, o.c1), en(o.t2, o.c2)); self.mata(o, &mut e); let ver = self.en_marco(&mut e, r); c.push_str(&ver);
            }
            // "$a,$b" seguido: se juntan todos los trozos de una vez, sin crear un texto por cada uno.
            "ROPE_INIT" if mem => {
                let mut j = i; let mut l = vec![]; let mut su = String::new();
                loop {
                    let x = &self.f.ops[j]; let nom = format!("r{}", l.len()); let mut p = String::new(); self.trozo(j, &nom, x.t2, x.o2, x.c2, &e, &mut p)?; c.push_str(&p); l.push(format!("&{nom}"));
                    if temp(x.t2) { if e[sl(x.c2)].t == M { let _ = write!(su, "zval_ptr_dtor_nogc(V({})); ", x.c2); } e[sl(x.c2)] = MEM }
                    if self.n(j) == "ROPE_END" { break }
                    j += 1; while self.n(j) == "NOP" { j += 1 }
                    if !matches!(self.n(j), "ROPE_ADD" | "ROPE_END") || l.len() >= 16 { return None }
                }
                let r = self.f.ops[j].res as i64; c = c.replace("@S", &self.q(i)); let ver = self.en_marco(&mut e, r);
                let _ = write!(c, "const tro *tt[] = {{ {} }}; zval n; r_cuerda(&n, tt, {}); {su}ZVAL_COPY_VALUE(V({r}), &n); {ver}", l.join(", "), l.len()); return Some(self.sigue(j + 1, c, e));
            }
            "ASSIGN_OP" if o.t1 == CV => {
                let m = oper(o.ext)?; let v = o.c1; let memoria = matches!(e[sl(v)].t, M | A | F);
                if memoria { self.gnum.borrow_mut().insert(sl(v)); }
                tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?;
                if memoria { return None }
                ta = self.toma("a", CV, 0, v, &e, &mut c)?;
                let (t, p, x) = self.arit(m, ta, tb)?; self.mata(o, &mut e); let _ = write!(c, "{p}{} y_ = {x}; ", ctipo(t));
                let q = self.pon(&mut e, v, t, "y_"); c.push_str(&q);
                if res { let q = self.pon(&mut e, r, t, "y_"); c.push_str(&q); }
            }
            "FREE" if e[sl(o.c1)].t != M => { if e[sl(o.c1)].t == W { return None } self.mata(o, &mut e); }
            "FREE" | "FE_FREE" if mem && e[sl(o.c1)].t == M => {
                let q = self.q(i); self.mata(o, &mut e);
                // La tabla de un foreach sujetaba los elementos a los que apunta su variable.
                if n == "FE_FREE" { for s in 0..self.f.last_var as usize { if e[s].t == F && self.f.ops.iter().any(|x| self.e.n(x) == "FE_FETCH_R" && x.c1 == o.c1 && x.t2 == CV && x.c2 as usize == of(s)) { c.push_str(&self.guarda(s, e[s])); let _ = self.en_marco(&mut e, of(s) as i64); } } c.push_str(&self.vistas(&e)); }
                let z = o.c1; let _ = write!(c, "zval g; if (UNEXPECTED(Z_ISREF_P(V({z}))){}) goto {q}; {}ZVAL_COPY_VALUE(&g, V({z})); {}", if n == "FE_FREE" { format!(" || UNEXPECTED(Z_TYPE_P(V({z})) != IS_ARRAY)") } else { String::new() }, self.mira(&e, &format!("V({z})"), &q), self.tira(i, &e, false));
            }
            "COALESCE" if o.t1 != K => {
                let d = self.e.saltos(i)[0]; let t = e[sl(o.c1)].t; self.mata(o, &mut e); let mut f = e.clone();
                if t == W { return None }
                if enmem(t) {
                    if !mem { return None } let q = self.q(i);
                    let ver = if t == P && temp(o.tr) { f[sl(r)] = Ra { t: P, l: false }; let _ = write!(c, "if (Z_TYPE_P(p{0}) <= IS_NULL) goto @1; p{r} = p{0}; ", o.c1); String::new() }
                        else if t == M && temp(o.t1) { let _ = write!(c, "zval n; if (UNEXPECTED(Z_ISREF_P(V({0})))) goto {q}; if (Z_TYPE_P(V({0})) <= IS_NULL) goto @1; ZVAL_COPY_VALUE(&n, V({0})); ZVAL_COPY_VALUE(V({r}), &n); ", o.c1); self.en_marco(&mut f, r) }
                        else { let v = self.en_marco(&mut f, r); let _ = write!(c, "zval n, *n_ = {}; if (Z_TYPE_P(n_) <= IS_NULL) goto @1; ZVAL_COPY(&n, n_); ZVAL_COPY_VALUE(V({r}), &n); {}", Self::sitio(t, o.c1), self.compartida(true, &f)); v };
                    let _ = write!(c, "{ver}goto @0;"); return Some((c, vec![Sal { a: d, e: f, pre: String::new() }, Sal { a: i + 1, e, pre: String::new() }]));
                }
                match t { Z | N => return Some(self.sigue(i + 1, c, e)), L | D | B | C | T => {} _ => return None }
                ta = self.toma("a", o.t1, o.o1, o.c1, e0, &mut c)?; let q = self.pon(&mut f, r, ta, "a");
                if ta == T { c.push_str("if (a.t <= IS_NULL) goto @1; "); }
                let _ = write!(c, "{q}goto @0;");
                return Some((c, vec![Sal { a: d, e: f, pre: String::new() }, Sal { a: i + 1, e, pre: String::new() }]));
            }
            "STRLEN" | "COUNT" if o.t1 != K && mem => {
                let t1 = e[sl(o.c1)].t; if !(matches!(t1, P | F) || (matches!(t1, M | A) && o.t1 == CV)) { return None }
                let (t, x) = if n == "STRLEN" { ("IS_STRING", "Z_STRLEN_P(q)") } else { ("IS_ARRAY", "zend_hash_num_elements(Z_ARRVAL_P(q))") };
                let _ = write!(c, "zval *q = {}; if (UNEXPECTED(Z_TYPE_P(q) != {t})) goto @S; ", Self::sitio(t1, o.c1)); self.mata(o, &mut e);
                let q = self.pon(&mut e, r, L, x); c.push_str(&q);
            }
            // De un texto o una tabla escritos en el codigo.
            "FETCH_DIM_R" if o.t1 == K && o.t2 != K && o.t2 != 0 && mem => {
                let z = format!("K({i},{})", o.c1);
                match &self.f.lits[o.o1 as usize] {
                    Lit::Txt(v) => { self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; self.mata(o, &mut e); let _ = write!(c, "if (UNEXPECTED((zend_ulong) k >= {})) goto @S; ", v.len()); let q = self.pon(&mut e, r, C, &format!("(uint8_t) Z_STRVAL_P({z})[k]")); c.push_str(&q); }
                    Lit::Otro(7) => {
                        let h = self.para(o, i); let k = self.clave(i, o, &e, &mut c);
                        let q = if let Some(k) = &k { format!("zval *q = r_elem_{}({z}, {}); ", k.0, k.1) } else { self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; format!("zval *q = elem({z}, k); ") };
                        let su = self.suelta_clave(o, &e, &k); self.mata(o, &mut e); let _ = write!(c, "{q}if (UNEXPECTED(!q)) goto @S; "); let q = self.recoge(&mut e, r, h, &mut c); c.push_str(&q); c.push_str(&su);
                    }
                    _ => return None,
                }
            }
            "FETCH_DIM_R" | "FETCH_DIM_IS" | "FETCH_LIST_R" if o.t1 != K && o.t2 != 0 && mem => {
                let h = self.para(o, i); let t1 = e[sl(o.c1)].t; let lista = n == "FETCH_LIST_R";
                let k = self.clave(i, o, &e, &mut c);
                let q = if let Some(kx) = &k { self.elem_txt(kx, o, &e)? } else {
                    if o.t2 == K && !self.clave_ent(o) { return None }
                    self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?;
                    if lista && enmem(t1) && t1 != A { format!("zval *q = elem_l({}, k); ", Self::sitio(t1, o.c1)) } else { let q = self.elem(o.t1, o.c1, &e)?; if lista { format!("{q}if (UNEXPECTED(m{})) q = NULL; ", o.c1) } else { q } }
                };
                let su = self.suelta_clave(o, &e, &k); let tabla = Self::sitio(t1, o.c1);
                if !lista { self.mata(o, &mut e); } else if temp(o.t2) { e[sl(o.c2)] = MEM }
                if n == "FETCH_DIM_IS" {
                    if h == Pista::Num {
                        let p = self.pon(&mut e, r, T, "v");
                        let _ = write!(c, "{q}opn v = KZ(); if (!q) {{ if (UNEXPECTED(Z_TYPE_P({tabla}) != IS_ARRAY)) goto @S; }} else {{ if (UNEXPECTED(!lee_t(DER(q), &v))) goto @F; }} {su}{p}");
                    } else { let _ = write!(c, "{q}if (!q) {{ if (UNEXPECTED(Z_TYPE_P({tabla}) != IS_ARRAY)) goto @S; q = &NULO; }} "); let q = self.recoge(&mut e, r, Pista::Cont, &mut c); c.push_str(&q); c.push_str(&su); }
                } else if h == Pista::Letra && k.is_none() && !lista {
                    let (s, m) = if t1 == A { (format!("s{}", o.c1), format!("m{}", o.c1)) } else { let _ = write!(c, "char *s_ = NULL; zend_ulong m_ = 0; {{ zval *z = {tabla}; if (Z_TYPE_P(z) == IS_STRING) {{ s_ = Z_STRVAL_P(z); m_ = Z_STRLEN_P(z); }} }} "); ("s_".into(), "m_".into()) };
                    let p = self.pon(&mut e, r, C, "v");
                    let _ = write!(c, "zend_long v; if (EXPECTED((zend_ulong) k < {m})) v = (uint8_t) {s}[k]; else {{ {q}if (UNEXPECTED(!q) || UNEXPECTED(!una_letra(q = DER(q)))) goto @F; v = (uint8_t) Z_STRVAL_P(q)[0]; }} {p}");
                } else { let _ = write!(c, "{q}if (UNEXPECTED(!q)) goto @S; "); let q = self.recoge(&mut e, r, h, &mut c); c.push_str(&q); c.push_str(&su); }
            }
            "FETCH_OBJ_R" | "FETCH_OBJ_IS" if o.t2 == K && mem => {
                let h = self.para(o, i); let ob = self.objeto(o, &e)?; self.mata(o, &mut e); let _ = write!(c, "zval *q = prop({ob}, {}); if (UNEXPECTED(!q)) goto @S; ", o.ext & !1);
                let q = self.recoge(&mut e, r, h, &mut c); c.push_str(&q);
            }
            "FETCH_STATIC_PROP_R" | "FETCH_CONSTANT" | "FETCH_CLASS_CONSTANT" if mem => {
                let h = self.para(o, i);
                match n {
                    "FETCH_STATIC_PROP_R" => { let q = self.estatica(i, o, o.ext & !3)?; let _ = write!(c, "{q}if (UNEXPECTED(!q) || UNEXPECTED(Z_TYPE_P(q) == IS_UNDEF)) goto @S; "); }
                    "FETCH_CONSTANT" => { let _ = write!(c, "zend_constant *co = CACHE({}); if (UNEXPECTED(!co) || UNEXPECTED((uintptr_t) co & 1)) goto @S; zval *q = &co->value; if (Z_REFCOUNTED_P(q) && UNEXPECTED(GC_FLAGS(Z_COUNTED_P(q)) & GC_PERSISTENT)) goto @S; ", o.ext); }
                    _ if o.t2 == K && o.t1 == K => { let _ = write!(c, "zval *q = CACHE({} + 8); if (UNEXPECTED(!q)) goto @S; ", o.ext); }
                    _ if o.t2 == K && o.t1 == 0 && matches!(o.c1 & 15, 1 | 3) => { let _ = write!(c, "zend_class_entry *ce = {}; if (UNEXPECTED(!ce) || UNEXPECTED(CACHE({}) != (void *) ce)) goto @S; zval *q = CACHE({} + 8); ", if o.c1 & 15 == 1 { "X->func->common.scope" } else { "(Z_TYPE(X->This) == IS_OBJECT ? Z_OBJCE(X->This) : Z_CE(X->This))" }, o.ext, o.ext); }
                    _ => return None,
                }
                let q = self.recoge(&mut e, r, h, &mut c); c.push_str(&q);
            }
            "ISSET_ISEMPTY_STATIC_PROP" if mem => { let q = self.estatica(i, o, o.ext & !1)?; let _ = write!(c, "{q}if (UNEXPECTED(!q)) goto @S; "); return Some(self.vacio(i, o, e, c)) }
            "ISSET_ISEMPTY_PROP_OBJ" if o.t2 == K && mem => { let ob = self.objeto(o, &e)?; self.mata(o, &mut e); let _ = write!(c, "zval *q = prop({ob}, {}); if (UNEXPECTED(!q)) goto @S; ", o.ext & !1); return Some(self.vacio(i, o, e, c)) }
            "FETCH_STATIC_PROP_W" | "FETCH_STATIC_PROP_RW" if o.ext & 3 != 2 && mem => {
                if !self.sig_uso_w(r, i)? || self.hay_w(&e, 0) { return None }
                let q = self.estatica(i, o, o.ext & !3)?; let _ = write!(c, "uint32_t m; {q}if (UNEXPECTED(!(q = estatica_m(q, {}, &m))) || UNEXPECTED(Z_TYPE_P(q) != IS_ARRAY)) goto @S; p{r} = q; ", o.ext & !3); e[sl(r)] = Ra { t: W, l: false };
            }
            "FETCH_DIM_W" | "FETCH_DIM_RW" if o.t2 != 0 && o.t1 != K && mem => {
                let tabla = self.sig_uso_w(r, i)?; let k = self.clave(i, o, &e, &mut c); if k.is_none() { self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; }
                let su = self.suelta_clave(o, &e, &k); if temp(o.t2) { e[sl(o.c2)] = MEM }
                if self.hay_punteros(&e, o.c1) { return None }   // para PHP un temporal tambien es dueno de la tabla, y la copiaria antes de escribir
                let q = if let Some(k) = &k { self.elem_ws(i, k, o, &e)? } else { self.elem_w(i, o, &e)? }; c.push_str(&q);
                if tabla { c.push_str("if (UNEXPECTED(Z_TYPE_P(q) != IS_ARRAY)) goto @S; "); }
                c.push_str(&su);
                self.mata(o, &mut e); e[sl(r)] = Ra { t: W, l: false }; let _ = write!(c, "p{r} = q; ");
            }
            "FETCH_OBJ_W" | "FETCH_OBJ_UNSET" if o.t2 == K && o.ext & 3 != 1 && mem => {
                if !self.sig_uso_w(r, i)? || self.hay_w(&e, 0) { return None }
                let ob = self.objeto(o, &e)?;
                let _ = write!(c, "uint32_t m; zval *q = prop_m({ob}, {}, &m); if (UNEXPECTED(!q) || UNEXPECTED(Z_TYPE_P(q) != IS_ARRAY)) goto @S; p{r} = q; ", o.ext & !3); self.mata(o, &mut e); e[sl(r)] = Ra { t: W, l: false };
            }
            "ASSIGN_DIM" if !res && self.n(i + 1) == "OP_DATA" && o.t1 != K && mem => {
                let d = &self.f.ops[i + 1]; let t1 = e[sl(o.c1)].t; let v = o.c1; let k = if o.t2 == 0 { None } else { self.clave(i, o, &e, &mut c) }; let txt = k.is_some(); let su = self.suelta_clave(o, &e, &k);
                if t1 == M && o.t1 == CV && !txt { self.garr.borrow_mut().insert(sl(v)); }
                let entero = if d.t1 == K { self.toma("v", K, d.o1, d.c1, &e, &mut String::new()).is_none() } else { match e[sl(d.c1)].t { N | W => return None, F | P => self.uso_cv_o(d) != Pista::Num, M | A => d.t1 != CV || self.uso_cv(d.c1) != Pista::Num, _ => false } };
                if entero {
                    if o.t2 != 0 && !txt { self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; }
                    let q = self.q(i); c = c.replace("@S", &q); let (des, dos) = self.valor(i + 1, d.t1, d.o1, d.c1, &e, &mut c)?; c = c.replace(&self.q(i + 1), &q);
                    if temp(d.t1) { e[sl(d.c1)] = MEM } if temp(o.t2) { e[sl(o.c2)] = MEM }
                    if self.hay_punteros(&e, v) || !(t1 == W || (o.t1 == CV && (t1 == A || (t1 == M && txt)))) { return None }
                    let (z, solo) = (if t1 == W { format!("p{v}") } else { format!("DER(V({v}))") }, if t1 == W { e[sl(v)] = MEM; !self.puede_tirar(&e) } else { !self.puede_tirar(&e) } as u8);
                    let pon = if let Some(k) = &k { format!("r_mete_{}(z, {}, &n, &g, {solo})", k.0, k.1) } else if o.t2 == 0 { "(Z_TYPE_INFO(g) = IS_UNDEF, r_anade(z, &n))".into() } else { format!("r_mete(z, k, &n, &g, {solo})") };
                    let _ = write!(c, "X->opline = B + {i}; zval g, *z = {z}; ");
                    // $a[] = $b, siendo $b la misma tabla por otra referencia: PHP escribe en ella y se queda dentro de si misma.
                    // Y con $a[] = $b[0] la copia es otro dueno: PHP separa la tabla antes de escribir, y lo que se sabia de ella ya no vale.
                    if dos && t1 != W { let _ = write!(c, "if (UNEXPECTED(Z_ISREF_P(V({v}))) && Z_TYPE(n) == IS_ARRAY && Z_TYPE_P(z) == IS_ARRAY && Z_ARR(n) == Z_ARR_P(z)) {{ {des}goto {q}; }} "); }
                    let general = format!("if (UNEXPECTED(!{pon})) {{ {des}goto {q}; }} ");
                    if t1 == A && o.t2 == 0 { let _ = write!(c, "if (EXPECTED(cabe(z, n{v}, w{v}))) {{ HashTable *h = Z_ARRVAL_P(z); ZVAL_COPY_VALUE(k{v} + n{v}, &n); w{v} = ++n{v}; h->nNumUsed = n{v}; h->nNumOfElements++; h->nNextFreeElement = n{v}; ZVAL_UNDEF(&g); }} else {{ {general}{} }} ", self.vistas(&e)); }
                    else if t1 == A && !txt { let _ = write!(c, "zval *q; if (EXPECTED((zend_ulong) k < w{v}) && (q = k{v} + k, 1) && EXPECTED(!Z_ISREF_P(q)) && EXPECTED(Z_TYPE_P(q) != IS_UNDEF){}) {{ ZVAL_COPY_VALUE(&g, q); ZVAL_COPY_VALUE(q, &n); }} else {{ {general}{} }} ", if solo != 0 { " && EXPECTED(!Z_REFCOUNTED_P(q))" } else { "" }, self.vistas(&e)); }
                    else { let _ = write!(c, "{general}{}", self.vistas(&e)); }
                    let _ = write!(c, "{su}{}{}", self.compartida(dos, &e), if o.t2 == 0 { String::new() } else { self.tira(i, &e, true) });
                    return Some(self.sigue(i + 2, c, e));
                }
                let tv = self.toma("v", d.t1, d.o1, d.c1, &e, &mut c)?;
                if tv == T { c.push_str("if (UNEXPECTED(v.t == IS_UNDEF)) goto @F; "); }
                if o.t2 != 0 && !txt { self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; }
                if temp(d.t1) { e[sl(d.c1)] = MEM }
                if temp(o.t2) { e[sl(o.c2)] = MEM }
                if self.hay_punteros(&e, v) { return None }
                let (w, g) = (escribe("q", tv, "v"), escribe("&g", tv, "v")); let q = self.q(i);
                match t1 {
                    W | M | A if txt && (t1 == W || o.t1 == CV) => { let _ = write!(c, "zval g; {g} X->opline = B + {i}; if (UNEXPECTED(!r_pon_{}({}, {}, &g))) goto {q}; {su}{}", k.as_ref().unwrap().0, if t1 == W { format!("p{v}") } else { format!("DER(V({v}))") }, k.as_ref().unwrap().1, self.vistas(&e)); if t1 == W { e[sl(v)] = MEM; } }
                    A if o.t1 == CV && o.t2 == 0 => { let _ = write!(c, "zval g; {g} zval *z = DER(V({v})); if (EXPECTED(cabe(z, n{v}, w{v}))) {{ HashTable *h = Z_ARRVAL_P(z); ZVAL_COPY_VALUE(k{v} + n{v}, &g); w{v} = ++n{v}; h->nNumUsed = n{v}; h->nNumOfElements++; h->nNextFreeElement = n{v}; }} else {{ X->opline = B + {i}; if (UNEXPECTED(!r_anade(z, &g))) goto {q}; {} }} ", self.vistas(&e)); }
                    A if o.t1 == CV => { let _ = write!(c, "zval *q; if (EXPECTED((zend_ulong) k < w{v}) && (q = k{v} + k, 1) && EXPECTED(!Z_REFCOUNTED_P(q)) && EXPECTED(Z_TYPE_P(q) != IS_UNDEF)) {{ {w} }} else {{ zval g; {g} X->opline = B + {i}; if (UNEXPECTED(!r_pon(DER(V({v})), k, &g))) goto {q}; {} }} ", self.vistas(&e)); }
                    W => { let _ = write!(c, "zval g; {g} X->opline = B + {i}; if (UNEXPECTED(!{})) goto {q}; ", if o.t2 == 0 { format!("r_anade(p{v}, &g)") } else { format!("pon(p{v}, k, &g)") }); e[sl(v)] = MEM; }
                    _ => return None,
                }
                return Some(self.sigue(i + 2, c, e));
            }
            "ASSIGN_DIM_OP" if self.n(i + 1) == "OP_DATA" && o.t1 != K && o.t2 != 0 && mem => {
                let m = oper(o.ext)?; let d = &self.f.ops[i + 1];
                tb = self.toma("b", d.t1, d.o1, d.c1, &e, &mut c)?; let k = self.clave(i, o, &e, &mut c); if k.is_none() { self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; }
                if temp(d.t1) { e[sl(d.c1)] = MEM }
                let su = self.suelta_clave(o, &e, &k); if temp(o.t2) { e[sl(o.c2)] = MEM }
                if self.hay_punteros(&e, o.c1) { return None }
                let q = if let Some(k) = &k { self.elem_ws(i, k, o, &e)? } else { self.elem_w(i, o, &e)? }; c.push_str(&q); ta = self.lee("a", "q", self.u(), &mut c);
                let (t, p, x) = self.arit(m, ta, tb)?; let _ = write!(c, "{p}{} y_ = {x}; {} {su}", ctipo(t), escribe("q", t, "y_")); self.mata(o, &mut e);
                if res { let q = self.pon(&mut e, r, t, "y_"); c.push_str(&q); }
                return Some(self.sigue(i + 2, c, e));
            }
            "ASSIGN_OBJ" | "ASSIGN_STATIC_PROP" if !res && self.n(i + 1) == "OP_DATA" && (n.contains("STATIC") || o.t2 == K) && mem => {
                let d = &self.f.ops[i + 1]; let ca = o.ext; let q = self.q(i);
                let p = if n.contains("STATIC") { format!("{}q = estatica_m(q, {ca}, &m)", self.estatica(i, o, ca)?) } else { format!("zval *q = prop_m({}, {ca}, &m)", self.objeto(o, &e)?) };
                let mut va = String::new(); let (des, dos) = self.valor(i + 1, d.t1, d.o1, d.c1, &e, &mut va)?; va = va.replace(&self.q(i + 1), &q);
                self.mata(o, &mut e); if temp(d.t1) { e[sl(d.c1)] = MEM }
                if self.hay_punteros(&e, 0) { return None }
                // Los tipos que son clases no estan en la mascara: vale si el objeto que habia era de la misma.
                let _ = write!(c, "uint32_t m; {p}; if (UNEXPECTED(!q) || UNEXPECTED(Z_ISREF_P(q))) goto {q}; {}{va}zval g; if (UNEXPECTED(!((m >> Z_TYPE(n)) & 1)) && !(Z_TYPE(n) == IS_OBJECT && Z_TYPE_P(q) == IS_OBJECT && Z_OBJCE(n) == Z_OBJCE_P(q))) {{ {des}goto {q}; }} ZVAL_COPY_VALUE(&g, q); ZVAL_COPY_VALUE(q, &n); {}{}", self.mira(&e, "q", &q), self.compartida(dos, &e), self.tira(i, &e, true));
                return Some(self.sigue(i + 2, c, e));
            }
            "ASSIGN_OBJ" | "ASSIGN_OBJ_OP" | "ASSIGN_STATIC_PROP" | "ASSIGN_STATIC_PROP_OP" if self.n(i + 1) == "OP_DATA" && (n.contains("STATIC") || o.t2 == K) && mem => {
                let d = &self.f.ops[i + 1]; let suma = n.ends_with("_OP");
                if d.t1 != K && !suma { match e[sl(d.c1)].t { N | W => return None, M | A | F if d.t1 != CV || self.uso_cv(d.c1) != Pista::Num => return None, _ => {} } }
                tb = self.toma("b", d.t1, d.o1, d.c1, &e, &mut c)?;
                if tb == T { c.push_str("if (UNEXPECTED(b.t == IS_UNDEF)) goto @F; "); }
                if temp(d.t1) { e[sl(d.c1)] = MEM }
                if self.hay_punteros(&e, 0) { return None }
                let ca = if suma { d.ext } else { o.ext }; let q = if n.contains("STATIC") { format!("{}q = estatica_m(q, {ca}, &m)", self.estatica(i, o, ca)?) } else { format!("zval *q = prop_m({}, {ca}, &m)", self.objeto(o, &e)?) };
                let _ = write!(c, "uint32_t m; {q}; if (UNEXPECTED(!q) || UNEXPECTED(Z_REFCOUNTED_P(q))) goto @S; ");
                let (t, x) = if suma { ta = self.lee("a", "q", self.u(), &mut c); let (t, p, x) = self.arit(oper(o.ext)?, ta, tb)?; c.push_str(&p); (t, x) } else { (tb, "b".into()) };
                let _ = write!(c, "{} y_ = {x}; if (UNEXPECTED(!((m >> {}) & 1))) goto @S; {} ", ctipo(t), codigo(t, "y_"), escribe("q", t, "y_"));
                if res { let q = self.pon(&mut e, r, t, "y_"); c.push_str(&q); }
                return Some(self.sigue(i + 2, c, e));
            }
            "PRE_INC_OBJ" | "PRE_DEC_OBJ" | "POST_INC_OBJ" | "POST_DEC_OBJ" | "PRE_INC_STATIC_PROP" | "PRE_DEC_STATIC_PROP" | "POST_INC_STATIC_PROP" | "POST_DEC_STATIC_PROP" if (n.contains("STATIC") || o.t2 == K) && mem => {
                if self.hay_punteros(&e, 0) { return None }
                let q = if n.contains("STATIC") { format!("{}q = estatica_m(q, {}, &m)", self.estatica(i, o, o.ext)?, o.ext) } else { format!("zval *q = prop_m({}, {}, &m)", self.objeto(o, &e)?, o.ext) }; let (op, lim) = if n.contains("INC") { ("+", "ZEND_LONG_MAX") } else { ("-", "ZEND_LONG_MIN") };
                let _ = write!(c, "uint32_t m; {q}; if (UNEXPECTED(!q) || UNEXPECTED(Z_TYPE_P(q) != IS_LONG) || UNEXPECTED(Z_LVAL_P(q) == {lim})) goto @S; zend_long a = Z_LVAL_P(q); Z_LVAL_P(q) = a {op} 1; ");
                if res { let q = self.pon(&mut e, r, L, &if n.starts_with("PRE") { format!("a {op} 1") } else { "a".into() }); c.push_str(&q); }
            }
            // switch y match con muchos casos: PHP ya tiene hecha una tabla de cada valor a su sitio.
            "SWITCH_LONG" | "SWITCH_STRING" | "MATCH" if o.t1 != K && o.t2 == K && mem => {
                let ty = e[sl(o.c1)].t; let q = self.q(i); let que = match n { "SWITCH_LONG" => 0, "SWITCH_STRING" => 1, _ => 2 };
                let z = match ty { M | A | P | F => Self::sitio(ty, o.c1), L => { let _ = write!(c, "zval z; ZVAL_LONG(&z, l{}); ", o.c1); "&z".into() } C => { let _ = write!(c, "zval z; ZVAL_CHAR(&z, l{}); ", o.c1); "&z".into() } T => { let _ = write!(c, "if (UNEXPECTED(t{0}.t == IS_UNDEF)) goto {q}; zval z; esc_t(&z, t{0}); ", o.c1); "&z".into() } _ => return None };
                let v = self.e.saltos(i); let mut sal = vec![Sal { a: v[0], e: e.clone(), pre: String::new() }];
                let _ = write!(c, "switch (r_salto({z}, K({i},{}), {que})) {{ case -1: goto {q}; ", o.c2);
                if que != 2 { sal.push(Sal { a: i + 1, e: e.clone(), pre: String::new() }); c.push_str("case 1: goto @1; "); }
                for d in v[1..].iter().filter(|d| **d != v[0]).collect::<BTreeSet<_>>() { let _ = write!(c, "case {}: goto @{}; ", (*d - i) * 32, sal.len()); sal.push(Sal { a: *d, e: e.clone(), pre: String::new() }); }
                c.push_str("default: goto @0; }"); return Some((c, sal));
            }
            "UNSET_DIM" if o.t1 != K && o.t2 != 0 && mem => {
                let t1 = e[sl(o.c1)].t; if !(t1 == W || (o.t1 == CV && matches!(t1, M | A))) { return None }
                let q = self.q(i); let k = match self.clave(i, o, &e, &mut c) { Some((_, k)) => k, None => { self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; c.push_str("zval kk_; ZVAL_LONG(&kk_, k); "); "&kk_".into() } };
                c = c.replace("@S", &q); let su = if temp(o.t2) && e[sl(o.c2)].t == M { format!("zval_ptr_dtor_nogc(V({})); ", o.c2) } else { String::new() }; if !su.is_empty() && !c.contains("zval *kz") { return None }
                if self.hay_punteros(&e, o.c1) && t1 == W || t1 != W && self.hay_punteros(&e, -1) { return None }
                let z = if t1 == W { format!("p{}", o.c1) } else { format!("DER(V({}))", o.c1) }; self.mata(o, &mut e);
                let _ = write!(c, "X->opline = B + {i}; zval g; if (UNEXPECTED(!r_borra({z}, {k}, &g, {}))) goto {q}; {su}{}{}", !self.puede_tirar(&e) as u8, self.vistas(&e), self.tira(i, &e, true));
            }
            "ARRAY_KEY_EXISTS" if o.t2 != K && mem => {
                let h = self.quieto(o.t2, o.c2, &e)?; let q = self.q(i);
                let k = if o.t1 == K { format!("K({i},{})", o.c1) } else { match e[sl(o.c1)].t { L => { let _ = write!(c, "zval kk_; ZVAL_LONG(&kk_, l{}); ", o.c1); "&kk_".into() } C => { let _ = write!(c, "zval kk_; ZVAL_CHAR(&kk_, l{}); ", o.c1); "&kk_".into() } T => { let _ = write!(c, "if (UNEXPECTED(t{0}.t != IS_LONG)) goto {q}; zval kk_; ZVAL_LONG(&kk_, t{0}.l); ", o.c1); "&kk_".into() } _ => self.quieto(o.t1, o.c1, &e)? } };
                let _ = write!(c, "int q = r_hay({h}, {k}); if (UNEXPECTED(q < 0)) goto {q}; "); self.mata(o, &mut e); return Some(self.cond(i, o, e, c, "q"));
            }
            "ISSET_ISEMPTY_DIM_OBJ" if o.t1 != K && o.t2 != 0 && mem => {
                let vacio = o.ext & 1 != 0; let x = if vacio { "!v" } else { "q && Z_TYPE_P(DER(q)) > IS_NULL" }; let mirav = if vacio { format!("int v = q ? verdad_z(DER(q)) : 0; if (UNEXPECTED(v < 0)) goto {}; ", self.q(i)) } else { String::new() };
                let k = self.clave(i, o, &e, &mut c);
                if let Some(kx) = &k {
                    let q = self.elem_txt(kx, o, &e)?; let su = self.suelta_clave(o, &e, &k); let _ = write!(c, "{q}if (UNEXPECTED(!q) && UNEXPECTED(Z_TYPE_P({}) != IS_ARRAY)) goto @S; {mirav}{su}", Self::sitio(e[sl(o.c1)].t, o.c1)); self.mata(o, &mut e);
                    return Some(self.cond(i, o, e, c, x));
                }
                if o.t2 == K && !self.clave_ent(o) { return None }
                if o.t2 != K && e[sl(o.c2)].t == M && !(o.t2 == CV && self.uso_cv(o.c2) == Pista::Num) { return None }
                let t1 = e[sl(o.c1)].t; self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; let q = self.elem(o.t1, o.c1, &e)?;
                let _ = write!(c, "{q}if (UNEXPECTED(!q) && UNEXPECTED(Z_TYPE_P({}) != IS_ARRAY)) goto @S; {mirav}", Self::sitio(t1, o.c1)); self.mata(o, &mut e);
                return Some(self.cond(i, o, e, c, x));
            }
            "FE_RESET_R" if mem && o.t1 != 0 => {
                let q = self.q(i);
                if o.t1 == K { let _ = write!(c, "zval n; ZVAL_COPY(&n, K({i},{})); if (UNEXPECTED(Z_TYPE(n) != IS_ARRAY)) goto {q}; ", o.c1); }
                else if let Some(z) = self.quieto(o.t1, o.c1, &e) { let _ = write!(c, "zval n, *n_ = {z}; if (UNEXPECTED(Z_TYPE_P(n_) != IS_ARRAY)) goto {q}; ZVAL_COPY(&n, n_); "); }
                else if e[sl(o.c1)].t == M { let _ = write!(c, "zval n; if (UNEXPECTED(Z_TYPE_P(V({0})) != IS_ARRAY)) goto {q}; ZVAL_COPY_VALUE(&n, V({0})); ", o.c1); } else { return None }
                self.mata(o, &mut e); e[sl(r)] = MEM; let _ = write!(c, "ZVAL_COPY_VALUE(V({r}), &n); Z_FE_POS_P(V({r})) = 0; {}", self.vistas(&e));
            }
            "FE_FETCH_R" if mem && e[sl(o.c1)].t == M && (o.t2 == CV || temp(o.t2)) => {
                let d = self.e.saltos(i)[0]; let v = o.c2; let q = self.q(i); let fin = e.clone(); let previo = o.t2 == CV && matches!(e[sl(v)].t, M | A | F); let num = o.t2 == CV && self.gnum.borrow().contains(&sl(v));
                // La clave, si solo se usa como numero, en un registro: vale para listas; en las demas tablas se pasa al modo en que puede ser un texto.
                let kn = res && self.para(o, i) == Pista::Num; if kn { self.usa_k.set(true); }
                if previo { let _ = write!(c, "zval *d = V({v}); "); if num { c.push_str("if (UNEXPECTED(Z_REFCOUNTED_P(d))) goto @S; "); } }
                let _ = write!(c, "zval *f = V({}); if (UNEXPECTED(Z_TYPE_P(f) != IS_ARRAY)) goto {}; HashTable *h = Z_ARRVAL_P(f); uint32_t x = Z_FE_POS_P(f); zval *q; ", o.c1, if kn { "@S" } else { &q });
                if kn { c.push_str("if (UNEXPECTED(!HT_IS_PACKED(h))) goto @F; "); }
                let mut a = e.clone(); if o.t2 == CV && !num { a[sl(v)] = Ra { t: F, l: false } } if res && !kn { let _ = self.en_marco(&mut a, r); }
                if previo && !num { let _ = write!(c, "if (UNEXPECTED(Z_ISREF_P(d))) goto {q}; {}", self.mira(&a, "d", &q)); }
                c.push_str("zend_string *ks = NULL; zend_ulong kh; if (EXPECTED(HT_IS_PACKED(h))) { do { if (UNEXPECTED(x >= h->nNumUsed)) goto @0; q = h->arPacked + x++; } while (UNEXPECTED(Z_TYPE_P(q) == IS_UNDEF)); kh = x - 1; } else { Bucket *b; do { if (UNEXPECTED(x >= h->nNumUsed)) goto @0; b = h->arData + x++; } while (UNEXPECTED(Z_TYPE(b->val) == IS_UNDEF)); q = &b->val; ks = b->key; kh = b->h; } ");
                if num { let u = self.u(); self.lee("a", "DER(q)", u, &mut c); let p = self.pon(&mut e, v, u, "a"); let _ = write!(c, "Z_FE_POS_P(f) = x; {p}"); } else {
                    // foreach ($a as [$x, $y]): el temporal se queda con la referencia, no con lo que vale ahora.
                    if o.t2 != CV { let _ = write!(c, "if (UNEXPECTED(Z_ISREF_P(q))) goto {q}; "); }
                    c.push_str("Z_FE_POS_P(f) = x; "); }
                if res { if kn { let p = self.pon(&mut e, r, L, "kh"); c.push_str(&p); } else { let ver = self.en_marco(&mut e, r); let _ = write!(c, "if (ks) ZVAL_STR_COPY(V({r}), ks); else ZVAL_LONG(V({r}), kh); {ver}"); } }
                if !num {
                    if previo { c.push_str("zval g; ZVAL_COPY_VALUE(&g, d); "); }
                    if o.t2 == CV { e[sl(v)] = Ra { t: F, l: false }; let _ = write!(c, "if (UNEXPECTED(Z_ISREF_P(q))) {{ ZVAL_COPY(V({v}), Z_REFVAL_P(q)); p{v} = V({v}); {} }} else {{ ZVAL_UNDEF(V({v})); p{v} = q; }} ", self.vistas(&e)); } else { e[sl(v)] = Ra { t: P, l: false }; let _ = write!(c, "p{v} = DER(q); "); }
                    if previo { let t = self.tira(i, &e, true); c.push_str(&t); }
                }
                c.push_str("goto @1;"); return Some((c, vec![Sal { a: d, e: fin, pre: String::new() }, Sal { a: i + 1, e, pre: String::new() }]));
            }
            // Tablas escritas en el codigo, elemento a elemento.
            "INIT_ARRAY" if o.t1 == 0 && mem => { self.mata(o, &mut e); let ver = self.en_marco(&mut e, r); let _ = write!(c, "ZVAL_ARR(V({r}), zend_new_array(0)); {ver}"); }
            "INIT_ARRAY" | "ADD_ARRAY_ELEMENT" if o.ext & 1 == 0 && mem => {
                let q = self.q(i); let ini = n == "INIT_ARRAY"; if !temp(o.tr) { return None }
                if o.t2 != 0 && !self.clave_txt(o) { self.ent("k", o.t2, o.o2, o.c2, &e, &mut c)?; }
                let (des, dos) = self.valor(i, o.t1, o.o1, o.c1, &e, &mut c)?; self.mata(o, &mut e); e[sl(r)] = MEM;
                let _ = write!(c, "HashTable *h = {}; ", if ini { format!("tabla({}, {})", o.ext >> 2, (o.ext >> 1) & 1) } else { format!("Z_ARRVAL_P(V({r}))") });
                let mete = if o.t2 == 0 { "agrega(h, &n)".into() } else if self.clave_txt(o) { format!("zend_hash_add(h, Z_STR_P(K({i},{})), &n) != NULL", o.c2) } else { "zend_hash_index_add(h, k, &n) != NULL".to_string() };
                if ini { let _ = write!(c, "(void) ({mete}); ZVAL_ARR(V({r}), h); "); } else { let _ = write!(c, "if (UNEXPECTED(!({mete}))) {{ {des}goto {q}; }} "); }
                c.push_str(&self.compartida(dos, &e));
            }
            // Argumentos: del registro a su sitio en la llamada que se prepara.
            "SEND_VAL" | "SEND_VAR" | "SEND_VAL_EX" | "SEND_VAR_EX" if o.t2 != K && mem => {
                let q = self.q(i); if n.ends_with("EX") { let _ = write!(c, "if (UNEXPECTED({}(X->call->func, {}))) goto {q}; ", if n == "SEND_VAL_EX" { "ARG_MUST_BE_SENT_BY_REF" } else { "ARG_SHOULD_BE_SENT_BY_REF" }, o.c2); }
                let (_, dos) = self.valor(i, o.t1, o.o1, o.c1, &e, &mut c)?; self.mata(o, &mut e); let _ = write!(c, "ZVAL_COPY_VALUE(ZEND_CALL_VAR(X->call, {r}), &n); {}", self.compartida(dos, &e));
            }
            "VERIFY_RETURN_TYPE" if o.t1 != 0 && o.t1 != K => {
                if enmem(e[sl(o.c1)].t) || e[sl(o.c1)].t == N { return None }
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?;
                let _ = write!(c, "if (UNEXPECTED(!(({} >> {}) & 1))) goto @S; ", if let Some(p) = &self.pura { format!("RT{}", p.0) } else { "ZEND_TYPE_PURE_MASK(X->func->common.arg_info[-1].type)".into() }, codigo(ta, "a"));
            }
            "RETURN" => {
                if !mem {
                    ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?;
                    if !matches!(ta, L | D | B | T | Z | C) { return None }
                    let q = match self.ret.get() { None => if matches!(ta, Z | C) { T } else { ta }, Some(x) if x == ta => ta, _ => T }; self.ret.set(Some(q));
                    if ta == T { c.push_str("if (UNEXPECTED(a.t == IS_UNDEF)) goto @F; "); }
                    let _ = write!(c, "return {};", if q == T { opn(ta, "a") } else { "a".into() });
                    return Some((c, vec![]));
                }
                // Las variables de un archivo siguen vivas al terminar: las pueden leer una funcion de cierre o quien lo incluyo.
                if self.prin { c.push_str(&self.guarda_todo(&e)); } else if o.t1 != K { let s = sl(o.c1); c.push_str(&self.guarda(s, e[s])); }
                c.push_str(&self.e.cuerpo(i));
                return Some((c, vec![]));
            }
            "FRAMELESS_ICALL_2" => {
                let x = match self.f.sin_marco.get(&i)?.as_str() { "min" => "a < b ? a : b", "max" => "a > b ? a : b", _ => return None };
                ta = self.toma("a", o.t1, o.o1, o.c1, &e, &mut c)?; tb = self.toma("b", o.t2, o.o2, o.c2, &e, &mut c)?;
                if (ta, tb) != (L, L) { return None }
                self.mata(o, &mut e); let q = self.pon(&mut e, r, L, x); c.push_str(&q);
            }
            "INIT_FCALL" | "INIT_FCALL_BY_NAME" | "INIT_NS_FCALL_BY_NAME" | "INIT_METHOD_CALL" | "INIT_STATIC_METHOD_CALL" => return self.llamada(i, e0),
            _ => return None,
        }
        Some(self.sigue(i + 1, c, e))
    }
    fn para(&self, o: &Op, i: usize) -> Pista {
        let (p, r) = (if o.tr & 8 != 0 { self.uso_cv(o.res as i64) } else { self.pista(o.res as i64, i) }, o.res as i64);
        // Se toma por numero, pero acaba de clave de una tabla: puede ser un texto, y para eso esta el modo 4.
        if p == Pista::Num && self.modo < 4 && self.pura.is_none() && !self.usa_k.get() {
            let v = if o.tr & 8 != 0 { Some(r) } else { self.f.ops[i + 1..].iter().find(|x| (temp(x.t1) && x.c1 == r) || (temp(x.t2) && x.c2 == r)).and_then(|x| if self.n_de(x) == "ASSIGN" && x.t2 & 6 != 0 && x.c2 == r { Some(x.c1) } else { None }) };
            if let Some(v) = v { if self.f.ops.iter().any(|x| x.t2 == CV && x.c2 == v && matches!(self.n_de(x), "FETCH_DIM_R" | "FETCH_DIM_IS" | "ISSET_ISEMPTY_DIM_OBJ" | "ASSIGN_DIM" | "ASSIGN_DIM_OP" | "FETCH_DIM_W" | "FETCH_DIM_RW" | "UNSET_DIM")) { self.usa_k.set(true); } }
        }
        p
    }
    /// Deja en el hueco r el valor apuntado por q, segun para que se vaya a usar.
    fn recoge(&self, e: &mut Est, r: i64, h: Pista, c: &mut String) -> String {
        match h {
            // En una variable, que puede durar mas que la tabla, una copia; lo que hubiera antes no era de nadie (si no, el compilador de PHP no la habria puesto de resultado).
            Pista::Cont | Pista::Otro | Pista::Verd if sl(r) < self.f.last_var as usize => { let ver = self.en_marco(e, r); format!("zval n; ZVAL_COPY(&n, DER(q)); ZVAL_COPY_VALUE(V({r}), &n); {}{ver}", self.compartida(true, e)) }
            Pista::Cont | Pista::Otro | Pista::Verd => { e[sl(r)] = Ra { t: P, l: false }; format!("p{r} = DER(q); ") }
            Pista::Letra => { self.lee("v", "DER(q)", C, c); self.pon(e, r, C, "v") }
            Pista::Num => { let u = self.u(); self.lee("v", "DER(q)", u, c); self.pon(e, r, u, "v") }
        }
    }
    /// Quien usa el puntero que se va a modificar: Some(true) si como tabla, Some(false) si como numero (++), None si otra cosa.
    fn sig_uso_w(&self, r: i64, i: usize) -> Option<bool> {
        let k = (i + 1..self.f.ops.len()).find(|k| { let o = &self.f.ops[*k]; (temp(o.t1) && o.c1 == r) || (temp(o.t2) && o.c2 == r) })?;
        if self.f.ops[k].c1 != r { return None }
        match self.n(k) { "ASSIGN_DIM" | "ASSIGN_DIM_OP" | "FETCH_DIM_W" | "FETCH_DIM_RW" | "UNSET_DIM" => Some(true), "PRE_INC" | "PRE_DEC" | "POST_INC" | "POST_DEC" => Some(false), _ => None }
    }

    /// Llamada entera (preparar, argumentos y llamar) a una funcion de C equivalente o a una funcion pura. Si algo falla dentro, se repite desde el principio con PHP.
    fn llamada(&self, i: usize, e0: &Est) -> Option<Paso> {
        let (nom, corto) = self.nombre(i)?;
        let propia = self.pura.as_ref().filter(|_| self.f.nombre.to_lowercase() == nom).map(|p| Pura { id: p.0.clone(), par: p.1.clone(), ret: p.2.unwrap_or(M) });
        // Una funcion sin tipos escritos puede tener dos versiones: con sus parametros enteros y con decimales («nombre#d»).
        let mut hay: Vec<(String, Pura)> = [nom.clone(), format!("{nom}#d")].into_iter().filter_map(|k| self.puras.get(&k).map(|p| (k, p.clone()))).collect();
        if let Some(p) = propia { let k = if p.id.ends_with('x') { format!("{nom}#d") } else { nom.clone() }; hay.retain(|x| x.0 != k); hay.push((k, p)); }
        let pura = hay.first();
        // Solo DO_ICALL dice por si mismo que es la funcion de PHP; en los demas casos se mira la que PHP encontro la primera vez.
        let es_php = format!("if (UNEXPECTED(!es_interna(CACHE({}), {}))) goto @S; ", self.f.ops[i].res, corto.len());
        if pura.is_none() && self.n(i) != "INIT_FCALL" && matches!(corto.as_str(), "strlen" | "count") && self.pura.is_none() && self.n(i + 1).starts_with("SEND_VAR") && self.f.ops[i + 1].t2 != K && self.f.ops[i + 1].t1 == CV && self.n(i + 2).starts_with("DO_") {
            let c1 = self.f.ops[i + 1].c1; if !enmem(e0[sl(c1)].t) { return None }
            let (t, x) = if corto == "strlen" { ("IS_STRING", "Z_STRLEN_P(q)") } else { ("IS_ARRAY", "zend_hash_num_elements(Z_ARRVAL_P(q))") };
            let mut e = e0.clone(); let mut c = format!("{es_php}zval *q = {}; if (UNEXPECTED(Z_TYPE_P(q) != {t})) goto @S; ", Self::sitio(e0[sl(c1)].t, c1)); let o = &self.f.ops[i + 2];
            if o.tr & 14 != 0 { let p = self.pon(&mut e, o.res as i64, L, x); c.push_str(&p); }
            return Some(self.sigue(i + 3, c, e));
        }
        if pura.is_none() && !intrinseca(&corto) { return None }
        let mut e = e0.clone(); let mut c = String::from("{ "); let mut arg: Vec<(Ty, String)> = vec![]; let mut j = i + 1;
        loop {
            if j >= self.f.ops.len() { return None }
            let o = &self.f.ops[j];
            match self.n(j) {
                "SEND_VAL" | "SEND_VAR" | "SEND_VAL_EX" | "SEND_VAR_EX" if o.t2 != K => {
                    let v = format!("v{i}_{}", arg.len()); let mut p = String::new();
                    let t = self.toma("a", o.t1, o.o1, o.c1, &e, &mut p)?;
                    if t == T { p.push_str("if (UNEXPECTED(a.t == IS_UNDEF)) goto @F; "); }
                    let _ = write!(c, "{} {v}; {{ {p}{v} = a; }} ", ctipo(t)); arg.push((t, v)); self.mata(o, &mut e); j += 1;
                }
                "DO_ICALL" | "DO_UCALL" | "DO_FCALL_BY_NAME" | "DO_FCALL" => break,
                "ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "SL" | "SR" | "BW_AND" | "BW_OR" | "BW_XOR" | "BW_NOT" | "CAST" | "FETCH_DIM_R" | "FETCH_OBJ_R" | "STRLEN" | "COUNT" | "POW" | "INIT_FCALL" | "INIT_FCALL_BY_NAME" | "INIT_NS_FCALL_BY_NAME" | "INIT_METHOD_CALL" | "INIT_STATIC_METHOD_CALL" | "FETCH_CONSTANT" | "FETCH_CLASS_CONSTANT" | "FETCH_STATIC_PROP_R" | "NOP" | "FRAMELESS_ICALL_2" => {
                    let (t, mut s) = self.nativo(j, &e)?;
                    if s.len() != 1 || !t.ends_with("goto @0;") { return None }
                    let _ = write!(c, "{{ {} }} ", &t[..t.len() - 8]); let q = s.pop().unwrap(); e = q.e;
                    if q.a <= j { return None }
                    j = q.a;
                }
                _ => return None,
            }
        }
        let o = &self.f.ops[j]; let (t, x): (Ty, String);
        if !hay.is_empty() {
            let (clave, p) = hay.iter().find(|(k, p)| arg.len() == p.par.len() && p.par.iter().zip(&arg).all(|(q, (t, _))| q == t || (matches!(q, L | D) && *t == T) || ((*q, *t) == (D, L) && !k.ends_with("#d"))))?;
            let mut l = vec![];
            for (q, (t, v)) in p.par.iter().zip(&arg) {
                l.push(match (q, t) {
                    (L, L) | (D, D) | (B, B) => v.clone(), (D, L) => format!("(double) {v}"),
                    (L, T) => { let _ = write!(c, "if (UNEXPECTED({v}.t != IS_LONG)) goto @F; "); format!("{v}.l") }
                    (D, T) if clave.ends_with("#d") => { let _ = write!(c, "if (UNEXPECTED({v}.t != IS_DOUBLE)) goto @F; "); format!("DBL({v})") }
                    (D, T) => { let _ = write!(c, "if (UNEXPECTED(!NUMERO({v}))) goto @F; "); format!("DE({v})") }
                    _ => return None,
                })
            }
            // Como se sabe que la funcion es esa: 0, por la cache de la llamada; 1, un metodo de $this; 2, uno estatico; 3, uno de un objeto que hay en una variable.
            let lla = &self.f.ops[i]; let ca = lla.res; let modo = match self.n(i) { "INIT_METHOD_CALL" if lla.t1 == 0 => 1, "INIT_METHOD_CALL" if lla.t1 == CV => 3, "INIT_METHOD_CALL" => return None, "INIT_STATIC_METHOD_CALL" => 2, _ => 0u8 };
            if modo == 3 && (self.pura.is_some() || e0[sl(lla.c1)].t != M) { return None }
            self.llama.borrow_mut().insert((ca as i64, clave.clone(), modo));
            if p.ret == M { return Some((String::from("goto @F;"), vec![])) }   // aun no se sabe que devuelve: en la siguiente vuelta
            if self.pura.is_none() { let _ = write!(c, "{}if (UNEXPECTED(!OK{}(CACHE({}), ce_)) || UNEXPECTED(!hueco_pila())) goto @S; ", match modo {
                0 => "zend_class_entry *ce_ = NULL; ".into(), 2 => format!("zend_class_entry *ce_ = NULL; if (UNEXPECTED(!es_estatica(CACHE({})))) goto @S; ", ca + 8), 1 => format!("zend_class_entry *ce_ = Z_OBJCE(X->This); if (UNEXPECTED(CACHE({ca}) != (void *) ce_)) goto @S; "),
                _ => format!("zend_object *ob_ = obj_de(V({})); if (UNEXPECTED(!ob_) || UNEXPECTED(CACHE({ca}) != (void *) ob_->ce)) goto @S; zend_class_entry *ce_ = ob_->ce; ", lla.c1),
            }, p.id, if modo == 0 { ca } else { ca + 8 }); }
            let _ = write!(c, "{} y{i} = N{}({}); if (UNEXPECTED(aborta)) {{ {}goto @F; }} ", ctipo(p.ret), p.id, l.join(", "), if self.pura.is_none() { format!("aborta = 0; CASTIGA({}); ", p.id) } else { String::new() });
            t = p.ret; x = format!("y{i}");
        } else {
            if self.n(j) != "DO_ICALL" { if self.pura.is_some() { return None } c.push_str(&es_php); }
            let a: Vec<(Ty, &str)> = arg.iter().map(|x| (x.0, x.1.as_str())).collect(); let mut d = vec![]; let mut pd = String::new();
            for (t, v) in &a { match t { L => d.push(format!("(double) {v}")), D => d.push(v.to_string()), T => { let _ = write!(pd, "if (UNEXPECTED(!NUMERO({v}))) goto @F; "); d.push(format!("DE({v})")) } _ => {} } }
            (t, x) = match (corto.as_str(), a.as_slice()) {
                ("round", [_]) if d.len() == 1 => { c.push_str(&pd); (D, format!("_php_math_round({}, 0, PHP_ROUND_HALF_UP)", d[0])) }
                ("round", [(L | D | T, _), (L, w)]) => { let _ = write!(c, "{pd}if (UNEXPECTED((zend_ulong) {w} > 15)) goto @S; "); (D, format!("_php_math_round({}, (int) {w}, PHP_ROUND_HALF_UP)", d[0])) }
                ("ord", [(C, v)]) => (L, v.to_string()),
                ("sqrt" | "sin" | "cos" | "tan" | "atan" | "exp" | "floor" | "ceil", [_]) if d.len() == 1 => { c.push_str(&pd); (D, format!("{corto}({})", d[0])) }
                ("fmod" | "atan2", [_, _]) if d.len() == 2 => { c.push_str(&pd); (D, format!("{corto}({}, {})", d[0], d[1])) }
                ("abs", [(L, v)]) => { let _ = write!(c, "if (UNEXPECTED({v} == ZEND_LONG_MIN)) goto @S; "); (L, format!("({v} < 0 ? -{v} : {v})")) }
                ("abs", [(D, v)]) => (D, format!("fabs({v})")),
                ("intdiv", [(L, v), (L, w)]) => { let _ = write!(c, "if (UNEXPECTED((zend_ulong) {w} + 1 <= 1)) goto @S; "); (L, format!("{v} / {w}")) }
                ("min" | "max", [(L, v), (L, w)]) => (L, format!("({v} {} {w} ? {v} : {w})", if corto == "min" { "<" } else { ">" })),
                _ => return None,
            };
        }
        if o.tr & 14 != 0 { let q = self.pon(&mut e, o.res as i64, t, &x); c.push_str(&q); }
        c.push_str("} "); Some(self.sigue(j + 1, c, e))
    }
    /// Lo que no se sabe hacer en registros: se guarda todo en el marco, lo hace el codigo de siempre y se vuelve a cargar lo que haya podido cambiar.
    fn fuera(&self, i: usize, e0: &Est) -> Paso {
        let o = &self.f.ops[i]; let n = self.n(i); let mut c = self.guarda_todo(e0); let ncv = self.f.last_var as usize; let ultima = i + 1 >= self.f.ops.len();
        let mut e: Est = e0.iter().map(|r| match r.t { A | P | W | M | F => MEM, t => Ra { t, l: true } }).collect(); self.mata(o, &mut e);
        let mut nuevo: BTreeSet<usize> = (0..ncv).filter(|s| e0[*s].t == A).collect();
        let data = !ultima && self.n(i + 1) == "OP_DATA"; let d = if data { Some(&self.f.ops[i + 1]) } else { None };
        if let Some(d) = d { if temp(d.t1) { e[sl(d.c1)] = MEM } }
        let lee = matches!(n, "ECHO" | "CONCAT" | "FAST_CONCAT" | "ROPE_INIT" | "ROPE_ADD" | "ROPE_END" | "SEND_VAL" | "SEND_VAR" | "SEND_VAL_EX" | "FETCH_DIM_R" | "FETCH_DIM_IS" | "FETCH_OBJ_R" | "FETCH_OBJ_IS" | "ISSET_ISEMPTY_CV" | "ISSET_ISEMPTY_DIM_OBJ" | "ISSET_ISEMPTY_PROP_OBJ"
            | "BOOL" | "BOOL_NOT" | "CAST" | "QM_ASSIGN" | "COUNT" | "STRLEN" | "TYPE_CHECK" | "INSTANCEOF" | "FE_RESET_R" | "FE_FREE" | "CASE" | "CASE_STRICT" | "IN_ARRAY" | "JMPZ" | "JMPNZ" | "JMPZ_EX" | "JMPNZ_EX" | "ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "POW" | "SL" | "SR" | "BW_AND" | "BW_OR" | "BW_XOR" | "BW_NOT"
            | "SPACESHIP" | "COALESCE" | "FREE" | "NEW" | "RETURN" | "INIT_FCALL" | "INIT_METHOD_CALL" | "FRAMELESS_ICALL_0" | "FRAMELESS_ICALL_1" | "FRAMELESS_ICALL_2" | "FRAMELESS_ICALL_3") || n.starts_with("IS_") || (matches!(n, "INIT_ARRAY" | "ADD_ARRAY_ELEMENT") && o.ext & 1 == 0);
        let solo1 = matches!(n, "ASSIGN" | "ASSIGN_OP" | "ASSIGN_DIM" | "ASSIGN_DIM_OP" | "FETCH_DIM_W" | "FETCH_DIM_RW" | "UNSET_DIM" | "ASSIGN_OBJ" | "ASSIGN_OBJ_OP");
        let mut toca = vec![];
        if o.tr & 14 != 0 { toca.push(o.res as i64) }
        if !lee { if o.t1 == CV { toca.push(o.c1) } if o.t2 == CV && !solo1 { toca.push(o.c2) } if let Some(d) = d { if d.t1 == CV && !solo1 { toca.push(d.c1) } } }
        for c in toca { let s = sl(c); e[s] = MEM; if s < ncv { nuevo.insert(s); } }
        // En el codigo suelto de un archivo las variables son globales: cualquier llamada puede cambiarlas o convertirlas en referencias.
        if self.prin { for s in 0..ncv { e[s] = MEM; nuevo.insert(s); } }
        let (gn, ga) = (self.gnum.borrow().clone(), self.garr.borrow().clone()); let mut pre = String::new();
        // Todo esta guardado: si al volver a cargar un numero no lo es, sigue la version de siempre en el destino (@G).
        for s in nuevo { if ga.contains(&s) { pre.push_str(&Self::vista(of(s))); e[s] = Ra { t: A, l: true }; } else if gn.contains(&s) { let u = self.u(); pre.push_str(&self.carga(s, u, "@G")); e[s] = Ra { t: u, l: true }; } }
        // Destinos: las etiquetas L que nombra el codigo de siempre.
        let txt = self.e.cuerpo(i).trim_end().to_string(); let mut sal: Vec<Sal> = vec![]; let mut out = String::new(); let mut rest = txt.as_str();
        let mut arista = |a: usize| -> usize { if let Some(k) = sal.iter().position(|x| x.a == a) { return k } sal.push(Sal { a, e: e.clone(), pre: pre.clone() }); sal.len() - 1 };
        loop {
            let (p, q) = (rest.find("goto L"), rest.find("SALTA_SI("));
            let (pos, largo, salta) = match (p, q) { (None, None) => break, (Some(p), Some(q)) if q < p => (q, 9, true), (None, Some(q)) => (q, 9, true), (Some(p), _) => (p, 6, false) };
            out.push_str(&rest[..pos]); rest = &rest[pos + largo..];
            let fin = rest.find(|x: char| !x.is_ascii_digit()).unwrap_or(rest.len()); let a: usize = rest[..fin].parse().unwrap(); rest = &rest[fin..]; let k = arista(a);
            if salta { let _ = write!(out, "if (opline == B + {a}) goto @{k}"); rest = &rest[1..]; } else { let _ = write!(out, "goto @{k}"); }
        }
        out.push_str(rest);
        if !out.ends_with("return;") && self.e.clase(n) != Clase::Sale && !ultima && !matches!(n, "JMP" | "FE_FETCH_R" | "FE_FETCH_RW") { let k = arista(i + 1); let _ = write!(out, " goto @{k};"); }
        else if !out.ends_with(';') { out.push_str(" return;"); }
        c.push_str(&out); (c, sal)
    }
    fn paso(&self, i: usize, e: &Est) -> (Paso, bool) { match self.nativo(i, e) { Some(p) => (p, true), None => (self.fuera(i, e), false) } }

    fn inicio(&self) -> usize { self.f.ops.iter().take_while(|o| matches!(self.e.n(o), "RECV" | "RECV_INIT")).count() }
    fn entrada(&self) -> Est {
        let mut e = vec![MEM; self.ns];
        for s in 0..self.f.last_var as usize {
            let m = self.f.ops.iter().find(|o| self.e.n(o) == "RECV" && o.res as usize == of(s)).map_or(0, |o| o.c2 as u32); let ra = |t| Ra { t, l: true };
            e[s] = if let Some(p) = &self.pura { if s < p.1.len() { Ra { t: p.1[s], l: false } } else { ra(N) } }
                else if s >= self.f.args as usize && !self.prin { ra(N) }
                else if m == 16 { ra(L) } else if m == 32 { ra(D) } else if m == 12 { ra(B) }
                else if self.garr.borrow().contains(&s) { ra(A) } else if self.gnum.borrow().contains(&s) { ra(self.u()) } else { MEM };
        }
        e
    }
    /// Tipos de cada hueco al llegar a cada instruccion.
    fn analiza(&self) -> Vec<Option<Est>> {
        loop {
            let g = (self.gnum.borrow().len(), self.garr.borrow().len()); let mut st: Vec<Option<Est>> = vec![None; self.f.ops.len()]; let ini = self.inicio();
            st[ini] = Some(self.entrada()); let mut pend = BTreeSet::from([ini]);
            while let Some(i) = pend.pop_first() {
                let e = st[i].clone().unwrap();
                let sal = match self.nativo(i, &e) { Some(p) => p.1, None if self.pura.is_some() => continue, None => self.fuera(i, &e).1 };
                for s in sal {
                    let nuevo = match &st[s.a] { None => s.e, Some(v) => v.iter().zip(&s.e).map(|(a, b)| Self::une(*a, *b)).collect() };
                    if st[s.a].as_ref() != Some(&nuevo) { st[s.a] = Some(nuevo); pend.insert(s.a); }
                }
            }
            if g == (self.gnum.borrow().len(), self.garr.borrow().len()) { return st }
        }
    }
    fn nuevo(e: &'a Emisor<'a>, modo: u8, puras: &'a Puras, pura: Option<(String, Vec<Ty>, Option<Ty>)>) -> Self {
        let f = e.f; let mut m = 80 + 16 * f.last_var as i64;
        for o in &f.ops { if o.t1 & 14 != 0 { m = m.max(o.c1 + 16) } if o.t2 & 14 != 0 { m = m.max(o.c2 + 16) } if o.tr & 14 != 0 { m = m.max(o.res as i64 + 16) } }
        Reg { e, f, modo, pura, puras, gnum: Default::default(), garr: Default::default(), usa_u: Cell::new(false), usa_k: Cell::new(false), ret: Cell::new(None), llama: Default::default(), ns: sl(m), prin: f.nombre.ends_with("{archivo}"), espia: std::env::var_os("OPMELT_ESPIA").is_some(), dentro: Default::default(), usos: Default::default() }
    }
    fn declara(&self) -> String { (0..self.ns).map(|s| { let o = of(s); format!("\tzend_long l{o}; double d{o}; opn t{o}; zval *p{o}, *k{o}; zend_ulong n{o}, w{o}, m{o}; char *s{o};\n") }).collect() }
    /// El codigo de todas las instrucciones alcanzables. `sale(i, estado, motivo)` da lo que se hace al abandonar.
    fn cuerpo(&self, st: &[Option<Est>], sale: &dyn Fn(usize, &Est, char) -> String) -> String {
        let m = self.modo; let mut c = String::new();
        for (i, e) in st.iter().enumerate() {
            let Some(e) = e else { continue };
            if self.dentro.borrow().as_ref().map_or(false, |d| !d[i]) { let _ = writeln!(c, "T{m}_{i}: {}goto G{i};", self.guarda_todo(e)); continue }
            let ((mut t, sal), nat) = if self.pura.is_some() { match self.nativo(i, e) { Some(p) => (p, true), None => ((String::from("goto @S;"), vec![]), false) } } else { self.paso(i, e) };
            for x in ['F', 'O', 'S'] { if t.contains(&format!("@{x}")) { t = t.replace(&format!("@{x}"), &format!("{x}{m}_{i}")); let _ = write!(t, "\n\t{x}{m}_{i}: {}{}", if self.espia { format!("ESPIA({}, {m}, {i}, \"{x} {}\"); ", self.f.sitio.rsplit(':').next().unwrap_or("0"), self.n(i)) } else { String::new() }, sale(i, e, x)); } }
            if self.espia { let q = format!("Q{m}_{i}: {{ "); t = t.replace(&q, &format!("{q}ESPIA({}, {m}, {i}, \"Q {}\"); ", self.f.sitio.rsplit(':').next().unwrap_or("0"), self.n(i))); if !nat { t = format!("ESPIA({}, {m}, {i}, \"- {}\"); {t}", self.f.sitio.rsplit(':').next().unwrap_or("0"), self.n(i)); } }
            for k in (0..sal.len()).rev() { t = t.replace(&format!("goto @{k}"), &format!("goto X{m}_{i}_{k}")); }
            let _ = writeln!(c, "T{m}_{i}: /* {} {} */ {{ {t}", self.n(i), if nat { "" } else { "-- PHP" });
            for (k, s) in sal.iter().enumerate() { let _ = writeln!(c, "\tX{m}_{i}_{k}: {}{}goto T{m}_{};", s.pre.replace("@G", &format!("L{}", s.a)), self.conv(&s.e, st[s.a].as_ref().unwrap()), s.a); }
            c.push_str("}\n");
        }
        c
    }
}
fn intrinseca(n: &str) -> bool { matches!(n, "ord" | "round" | "sqrt" | "sin" | "cos" | "tan" | "atan" | "exp" | "floor" | "ceil" | "fmod" | "atan2" | "abs" | "intdiv" | "min" | "max") }
fn oper(x: u32) -> Option<&'static str> { Some(match x { 1 => "ADD", 2 => "SUB", 3 => "MUL", 4 => "DIV", 5 => "MOD", 6 => "SL", 7 => "SR", 9 => "BW_OR", 10 => "BW_AND", 11 => "BW_XOR", 12 => "POW", _ => return None }) }

pub struct Registros { pub decl: String, pub cola: String, pub reentra: BTreeSet<usize> }
/// Version en registros de la funcion, o None si no tiene bucles que lo merezcan.
/// Modos: lo que no se sabe de que tipo es se supone entero (0), decimal (1) o cualquiera (2); 3, ademas, las cuentas que desbordan pasan a decimal sin salir; 4, ademas, las claves de las tablas pueden ser textos; 9, apagada.
pub fn registros(e: &Emisor, puras: &Puras) -> Option<Registros> {
    let mut r = con_bucles(e, puras); let nom = e.f.nombre.to_lowercase();
    let d: String = [(nom.clone(), e.id.to_string()), (format!("{nom}#d"), format!("{}x", e.id))].iter().filter_map(|(k, id)| puras.get(k).filter(|p| p.id == *id)).filter_map(|p| directa(e, p)).collect(); if d.is_empty() { return r }
    // La entrada: primero la funcion de C; si no puede ser, lo de siempre.
    let ini = e.f.ops.iter().take_while(|o| matches!(e.n(o), "RECV" | "RECV_INIT")).count(); let g = r.get_or_insert_with(|| Registros { decl: String::new(), cola: String::new(), reentra: BTreeSet::new() });
    let sigue = if g.reentra.insert(ini) { format!("G{ini}") } else { g.cola = g.cola.replacen(&format!("R{ini}: "), &format!("RB{ini}: "), 1); format!("RB{ini}") };
    g.cola = format!("R{ini}: {d}goto {sigue};\n{}", g.cola);
    r
}
/// Una funcion pura llamada desde PHP: se calcula con la funcion de C, el resultado se deja en el hueco de un RETURN y se sale por ese RETURN.
fn directa(e: &Emisor, p: &Pura) -> Option<String> {
    let f = e.f; let i = (0..f.ops.len()).find(|i| e.n(&f.ops[*i]) == "RETURN" && f.ops[*i].t1 & 14 != 0)?;
    let mut c = String::from("if (EXPECTED(1"); let mut a = vec![];
    for (k, t) in p.par.iter().enumerate() { let o = of(k); match t { D => { let _ = write!(c, " && Z_TYPE_P(V({o})) == IS_DOUBLE"); a.push(format!("Z_DVAL_P(V({o}))")) } B => { let _ = write!(c, " && (Z_TYPE_P(V({o})) | 1) == IS_TRUE"); a.push(format!("Z_TYPE_P(V({o})) == IS_TRUE")) } _ => { let _ = write!(c, " && Z_TYPE_P(V({o})) == IS_LONG"); a.push(format!("Z_LVAL_P(V({o}))")) } } }
    let _ = write!(c, ") && OK{}(X->func, Z_TYPE(X->This) == IS_OBJECT ? Z_OBJCE(X->This) : NULL) && hueco_pila()) {{ {} y = N{}({}); if (UNEXPECTED(aborta)) {{ aborta = 0; CASTIGA({}); }} else {{ {} {} }} }} ", p.id, ctipo(p.ret), p.id, a.join(", "), p.id, escribe(&format!("V({})", f.ops[i].c1), p.ret, "y"), e.cuerpo(i).trim_end());
    Some(c)
}
fn cuenta_op(e: &Emisor, i: usize) -> bool { !matches!(e.n(&e.f.ops[i]), "NOP" | "OP_DATA" | "JMP") }
fn es_cuenta(e: &Emisor, i: usize) -> bool { let o = &e.f.ops[i]; matches!(e.n(o), "ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "POW" | "SL" | "SR" | "BW_AND" | "BW_OR" | "BW_XOR" | "BW_NOT" | "PRE_INC" | "PRE_DEC" | "POST_INC" | "POST_DEC" | "IS_SMALLER" | "IS_SMALLER_OR_EQUAL" | "CAST") || matches!(e.n(o), "ASSIGN_OP" | "ASSIGN_DIM_OP" | "ASSIGN_OBJ_OP") && o.ext != 8 }
/// Cuanto del trabajo de esas instrucciones se puede hacer en registros, y el total. Lo mas metido cuenta mas; una llamada que se queda en PHP pesa mas que una instruccion: si el bucle es sobre todo llamar a otras, no se gana nada.
fn parte(e: &Emisor, r: &Reg, st: &[Option<Est>], prof: &[i32], de: usize, a: usize) -> (f64, f64) {
    let (mut s, mut t) = (0f64, 0f64); let llamada = tope("OPMELT_LLAMADA", 8) as f64;
    for i in de..a { if let Some(x) = &st[i] { let n = e.n(&e.f.ops[i]); if prof[i] > 0 && !matches!(n, "NOP" | "RECV" | "RECV_INIT" | "RETURN" | "VERIFY_RETURN_TYPE") {
        let p = 8f64.powi(prof[i].min(6)); if r.nativo(i, x).is_some() { s += p; t += p } else { t += p * if n.starts_with("DO_") { llamada } else { 1.0 } }
    } } }
    (s, t)
}
/// Las instrucciones de los bucles que merece la pena llevar a registros. Si uno no llega, se miran los que tiene dentro. A los largos se les pide mas, y los muy largos que no son cuentas no: dan pocas vueltas y no caben en la cache del procesador.
fn merecen(e: &Emisor, r: &Reg, st: &[Option<Est>], prof: &[i32]) -> Vec<bool> {
    let n = e.f.ops.len(); let mut fin: BTreeMap<usize, usize> = BTreeMap::new(); let mut bien = vec![false; n];
    for i in 0..n { for d in e.saltos(i) { if d <= i { let x = fin.entry(d).or_insert(i); *x = i.max(*x); } } }
    let mut v: Vec<(usize, usize)> = fin.into_iter().collect(); v.sort_by_key(|(d, f)| std::cmp::Reverse(f - d));
    for (d, f) in v {
        if bien[d] && bien[f] { continue }
        let ops = (d..=f).filter(|i| cuenta_op(e, *i)).count(); let cuentas = (d..=f).filter(|i| es_cuenta(e, *i)).count(); let (a, b) = parte(e, r, st, prof, d, f + 1);
        if b == 0.0 || a / b < if ops > 24 { 0.6 } else { 0.5 } || ops > if cuentas * 4 >= ops { 2000 } else { tope("OPMELT_LARGO", 300) } { continue }
        for i in d..=f { bien[i] = true }
    }
    bien
}
/// Con --solo-bucles: solo se entra por los bucles que lo merecen.
pub fn escoge(e: &Emisor, puras: &Puras) -> Option<Vec<bool>> {
    let n = e.f.ops.len(); if n > 4000 { return None }
    let mut prof = vec![0i32; n]; for i in 0..n { for d in e.saltos(i) { if d <= i { for x in d..=i { prof[x] += 1 } } } }
    let r = Reg::nuevo(e, 2, puras, None); let st = r.analiza(); Some(merecen(e, &r, &st, &prof))
}
fn tope(v: &str, x: usize) -> usize { std::env::var(v).ok().and_then(|x| x.parse().ok()).unwrap_or(x) }   // para las pruebas
fn con_bucles(e: &Emisor, puras: &Puras) -> Option<Registros> {
    let f = e.f; let nop = f.ops.len();
    if f.flags & (1 << 24) != 0 || nop > 4000 { return None }   // generadores, no
    for o in &f.ops {
        let n = e.n(o);
        if matches!(n, "INCLUDE_OR_EVAL" | "FETCH_R" | "FETCH_W" | "FETCH_RW" | "FETCH_IS" | "FETCH_UNSET" | "FETCH_FUNC_ARG" | "UNSET_VAR" | "ISSET_ISEMPTY_VAR" | "RECV_VARIADIC" | "YIELD" | "GENERATOR_CREATE" | "USER_OPCODE" | "FAST_CALL" | "FAST_RET") { return None }
        if n.starts_with("INIT_") && n.contains("FCALL") && o.t2 == K { for k in o.o2..o.o2 + 3 { if let Some(Lit::Txt(v)) = f.lits.get(k as usize) { if matches!(v.to_ascii_lowercase().as_slice(), b"extract" | b"compact" | b"parse_str" | b"mb_parse_str" | b"get_defined_vars" | b"func_get_args" | b"func_get_arg") { return None } } } }
    }
    let mut prof = vec![0i32; nop]; let mut cab = BTreeSet::new();
    for i in 0..nop { for d in e.saltos(i) { if d <= i { cab.insert(d); for x in d..=i { prof[x] += 1 } } } }
    // Sin bucles, solo si es corta y casi todo son cuentas: suele llamarla el bucle de otra.
    let corta = cab.is_empty(); if corta { if nop > 60 || f.nombre.ends_with("{archivo}") { return None } prof.fill(1); }
    let modos: Vec<Reg> = [0u8, 1, 2, 3, 4].into_iter().map(|m| Reg::nuevo(e, m, puras, None)).collect(); let st: Vec<Vec<Option<Est>>> = modos.iter().map(|m| m.analiza()).collect();
    // Bucle a bucle: los que no lo merecen se quedan en PHP y no estorban a los demas.
    if !corta {
        let bien = merecen(e, &modos[2], &st[2], &prof); let todos = (0..nop).all(|i| prof[i] == 0 || bien[i]);
        for i in 0..nop { if !bien[i] { prof[i] = 0 } }
        if prof.iter().all(|p| *p == 0) { return None }
        if !todos || e.bucles.is_some() { cab.retain(|i| bien[*i]); let d: Vec<bool> = (0..nop).map(|i| bien[i] && e.bucles.as_ref().map_or(true, |b| b.dentro[i])).collect(); for m in &modos { *m.dentro.borrow_mut() = Some(d.clone()); } }
    }
    let (a, b) = parte(e, &modos[2], &st[2], &prof, 0, nop);
    if std::env::var_os("OPMELT_DIAG").is_some() { let m = prof.iter().max().unwrap(); eprintln!("{} {}: {:.2} fuera: {}", e.id, f.nombre, a / b, (0..nop).filter(|i| prof[*i] >= (*m - 1).max(1) && st[2][*i].as_ref().map_or(false, |x| modos[2].nativo(*i, x).is_none())).map(|i| format!("{}{}", e.n(&f.ops[i]), if prof[i] == *m { "*" } else { "" })).collect::<Vec<_>>().join(" ")); }
    if corta && (b == 0.0 || a / b < 0.8 || a < 8.0 * 4.0) { return None }
    let mut re: BTreeSet<usize> = cab; re.insert(modos[0].inicio());
    for i in 0..nop - 1 { let n = e.n(&f.ops[i]); if e.clase(n) == Clase::Llama || n == "DO_UCALL" { re.insert(i + 1); } }
    let mut lista: Vec<u8> = if modos[0].usa_u.get() { vec![0, 1, 2, 3] } else { vec![2, 3] }; if modos[2].usa_k.get() { lista.push(4); }
    // Una version por modo sale cara: solo en bucles cortos o que son casi todo cuentas. En los demas, la que lo admite todo.
    let dentro: Vec<usize> = (0..nop).filter(|i| prof[*i] > 0 && cuenta_op(e, *i)).collect(); let cuentas = dentro.iter().filter(|i| es_cuenta(e, **i)).count();
    if dentro.len() * lista.len() > tope("OPMELT_CORTO", 120) && !(cuentas * 4 >= dentro.len() && dentro.len() <= 800) { lista = vec![*lista.last().unwrap()]; }
    let cuatro = lista.contains(&4); let sigue = |m: u8| lista.iter().copied().find(|x| *x > m).unwrap_or(9);
    re.retain(|i| e.n(&f.ops[*i]) != "OP_DATA" && lista.iter().all(|m| st[*m as usize][*i].as_ref().map_or(false, |e| e.iter().all(|r| !matches!(r.t, P | W)))));
    if let Some(d) = modos[0].dentro.borrow().as_ref() { re.retain(|i| d[*i]) }
    if re.is_empty() { return None }
    let mut c = String::new();
    for i in &re {
        let _ = write!(c, "R{i}: if (UNEXPECTED(modo == 9)) {{ if (++espera < 100000) goto G{i}; espera = 0; modo = {}; }} switch (modo) {{", lista[0]);
        for m in &lista { let r = &modos[*m as usize]; let _ = write!(c, " case {m}: "); for (s, x) in st[*m as usize][*i].as_ref().unwrap().iter().enumerate() { c.push_str(&r.carga(s, x.t, &format!("RF{i}"))); } let _ = write!(c, "goto T{m}_{i};"); }
        let _ = writeln!(c, " default: goto G{i}; }}\n\tRF{i}: {}if (++fallos > 40) {{ fallos = 0; modo = {}; }} goto G{i};", if modos[0].espia { format!("ESPIA({}, 0, {i}, \"entrada\"); ", f.sitio.rsplit(':').next().unwrap_or("0")) } else { String::new() }, if lista.len() == 1 { "9" } else if cuatro { "modo < 2 ? modo + 1 : modo == 4 ? 9 : 4" } else { "modo < 2 ? modo + 1 : 9" });
    }
    for m in &lista {
        let (r, m) = (&modos[*m as usize], *m);
        c.push_str(&r.cuerpo(&st[m as usize], &|i, e, x| {
            let (lim, sig) = match x { 'F' if m < 2 => (8, sigue(m)), 'F' if m < 4 && cuatro => (8, 4), 'F' => (2000, 9), 'O' if m < 3 => (8, sigue(2)), 'O' => (8, 9), _ => (20000, 9) };
            format!("{}if (++fallos > {lim}) {{ fallos = 0; modo = {sig}; }} goto G{i};", r.guarda_todo(e))
        }));
    }
    Some(Registros { decl: format!("\tstatic uint32_t modo = {}, fallos, espera;\n{}", std::env::var("OPMELT_MODO").ok().and_then(|x| x.parse().ok()).filter(|x| lista.contains(x)).unwrap_or(lista[0]),   // solo para las pruebas: empezar por otro modo
        modos[0].declara()), cola: c, reentra: re })
}
/// Busca las funciones puras y da su codigo. Una funcion puede llamar a otra pura ya encontrada o a si misma.
pub fn puras(todas: &[Emisor]) -> (Puras, String) {
    let mut p = Puras::new(); let mut veces: BTreeMap<String, usize> = BTreeMap::new(); let mut cod = String::new();
    for e in todas { let n = e.f.nombre.to_lowercase(); if let Some((_, m)) = n.split_once("::") { *veces.entry(format!("::{m}")).or_insert(0) += 1; } *veces.entry(n).or_insert(0) += 1; }
    loop {
        let antes = p.len();
        for (e, var) in todas.iter().flat_map(|e| [(e, L), (e, D)]) {
            let f = e.f; let nom = f.nombre.to_lowercase(); let base = &e.id; let (id, clave) = if var == L { (base.to_string(), nom.clone()) } else { (format!("{base}x"), format!("{nom}#d")) }; let id = &id; let mut libre = false;
            if veces[&nom] > 1 || p.contains_key(&clave) || nom.contains('{') || f.flags & (1 << 24 | 1 << 14 | 1 << 12) != 0 || f.ops.len() > 400 { continue }
            let par: Option<Vec<Ty>> = (0..f.args as usize).map(|k| f.ops.get(k).filter(|o| e.n(o) == "RECV" && o.res as usize == of(k)).and_then(|o| match o.c2 as u32 { 16 => Some(L), 32 => Some(D), 12 => Some(B), 1022 => { libre = true; Some(var) } _ => None })).collect();
            let Some(par) = par else { continue };
            if var == D && !libre { continue }
            let (mut ret, mut vale) = (None, None);
            for _ in 0..4 {
                let r = Reg::nuevo(e, 2, &p, Some((id.clone(), par.clone(), ret))); r.ret.set(ret); let st = r.analiza(); let y = r.ret.get();
                if y.is_none() { break }
                if y == ret { vale = Some((r, st)); break }
                ret = y;
            }
            let Some((r, st)) = vale else { continue };
            let (mut a, mut b) = (0, 0);
            for (i, x) in st.iter().enumerate() { if let Some(x) = x { b += 1; if r.nativo(i, x).is_some() { a += 1 } } }
            if a * 10 < b * 8 { continue }
            let ty = ret.unwrap(); let cu = r.cuerpo(&st, &|_, _, _| "goto falla;".into()); let ini = r.inicio();
            let mut firma = par.iter().enumerate().map(|(k, t)| format!("{} {}{}", ctipo(*t), if *t == D { "d" } else { "l" }, of(k))).collect::<Vec<_>>().join(", ");
            if firma.is_empty() { firma = "void".into() }
            let mut decl = r.declara();
            for (k, t) in par.iter().enumerate() { let o = of(k); decl = decl.replace(&if *t == D { format!("double d{o};") } else { format!("zend_long l{o};") }, ""); }
            // Antes de entrar desde PHP: que las llamadas de dentro sigan yendo a las mismas funciones (lo dice la cache de llamadas de PHP, que se llena la primera vez).
            let mut ok = String::from("1");
            for (c, n, modo) in r.llama.borrow().iter() {
                let f = if *modo == 0 { *c } else { c + 8 }; if *modo == 1 { let _ = write!(ok, " && rc && ce && *(zend_class_entry **) ((char *) rc + {c}) == ce"); }
                if *modo == 2 { let _ = write!(ok, " && rc && es_estatica(*(zend_function **) ((char *) rc + {f}))"); } let _ = write!(ok, " && rc && {}", if *n == clave { format!("*(zend_function **) ((char *) rc + {f}) == g") } else { format!("OK{}(*(zend_function **) ((char *) rc + {f}), {})", p[n].id, if *modo == 1 { "ce" } else { "NULL" }) });
            }
            let _ = write!(cod, "/* {} */ extern OCULTO char P{base}_0[]; static uint32_t RT{id}, NO{id}, CA{id};\nstatic int OK{id}(zend_function *g, zend_class_entry *ce) {{ if (UNEXPECTED(NO{id})) {{ NO{id}--; return 0; }} if (UNEXPECTED(!g) || g->type != ZEND_USER_FUNCTION || g->op_array.opcodes->handler != (const void *) P{base}_0 || !por_valor(g)) return 0; void **rc = RUN_TIME_CACHE(&g->op_array); if (!({ok})) return 0; uint32_t rt = g->common.fn_flags & ZEND_ACC_HAS_RETURN_TYPE ? ZEND_TYPE_PURE_MASK(g->common.arg_info[-1].type) : ~0u; if (RT{id} && RT{id} != rt) return 0; RT{id} = rt; return 1; }}\nstatic {} N{id}({firma})\n{{\n{decl}\tif (UNEXPECTED(sin_pila()) || INTERRUMPE()) goto falla;\n\tgoto T2_{ini};\n{cu}falla: aborta = 1; return {};\n}}\n", f.nombre.replace("*/", ""), ctipo(ty), if ty == T { "KZ()" } else { "0" });
            drop(r); let nueva = Pura { id: id.clone(), par, ret: ty }; if let Some((_, m)) = clave.split_once("::") { if veces[&format!("::{}", m.trim_end_matches("#d"))] == 1 { p.insert(format!("::{m}"), nueva.clone()); } } p.insert(clave, nueva);
        }
        if p.len() == antes { break }
    }
    (p, cod)
}
