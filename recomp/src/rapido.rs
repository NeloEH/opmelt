//! Caminos rapidos. Lo breve va en linea; lo voluminoso, en las rutinas compartidas de rt.c. Si algo no se puede, sigue el manejador de Zend.
use crate::{emite::Emisor, lee::{Lit, Op}};

const K: u32 = 1; const TMP: u32 = 2; const VAR: u32 = 4; const CV: u32 = 8;
fn temp(t: u32) -> bool { t & (TMP | VAR) != 0 }

impl<'a> Emisor<'a> {
    /// Puntero al operando.
    fn p(&self, i: usize, t: u32, crudo: i64) -> String { if t == K { format!("K({i},{crudo})") } else { format!("V({crudo})") } }
    /// Desplazamiento, o puntero si es literal.
    fn d(&self, i: usize, t: u32, crudo: i64) -> String { if t == K { format!("K({i},{crudo})") } else { crudo.to_string() } }
    /// Operando numerico con su tipo, conocido de antemano si es literal.
    fn o(&self, i: usize, t: u32, idx: i64, crudo: i64) -> String {
        if t != K { return format!("VA(V({crudo}))") }
        match &self.f.lits[idx as usize] { Lit::Ent(n) if *n != i64::MIN => format!("KL({n}L)"), Lit::Dec(d) => format!("KD({d}ull)"), _ => format!("VA(K({i},{crudo}))") }
    }
    /// Que hacer con un resultado logico `r`: guardarlo o saltar si la instruccion siguiente es JMPZ/JMPNZ.
    fn rama(&self, i: usize, o: &Op) -> String {
        if o.tr & 0x30 != 0 {
            let dst = self.saltos(i + 1)[0]; let (si, no) = if o.tr & 0x10 != 0 { (i + 2, dst) } else { (dst, i + 2) };
            format!("if (EXPECTED(r >= 0)) {{ if (r) goto L{si}; goto L{no}; }}")
        } else { format!("if (EXPECTED(r >= 0)) {{ ZVAL_BOOL(V({}), r); goto L{}; }}", o.res, i + 1) }
    }
    /// En un salto atras la interrupcion se mira antes: despues la rutina ya habria soltado los operandos.
    fn cond(&self, i: usize, o: &Op, exp: String) -> String {
        let atras = o.tr & 0x30 != 0 && self.saltos(i + 1)[0] <= i;
        format!("{{ int r = {}{exp}; {} }}", if atras { "INTERRUMPE() ? -1 : " } else { "" }, self.rama(i, o))
    }
    fn texto(&self, idx: i64) -> bool { matches!(self.f.lits[idx as usize], Lit::Txt(_)) }
    fn entero(&self, idx: i64) -> Option<i64> { match self.f.lits[idx as usize] { Lit::Ent(n) if n != i64::MIN => Some(n), _ => None } }
    /// Literal sin contador de referencias: basta copiar 16 bytes.
    fn simple(&self, idx: i64) -> bool { !matches!(self.f.lits[idx as usize], Lit::Otro(t) if t > 8) }

    /// Si el texto acaba en salto de linea, la instruccion queda completa y no hace falta el manejador de Zend detras.
    pub fn rapido(&self, i: usize, o: &Op, n: &str) -> Option<String> {
        let s = i + 1; let r = o.res; let h = o.man;
        // La ultima instruccion no tiene a donde seguir (codigo tras una llamada que nunca vuelve).
        if s >= self.f.ops.len() && n != "RETURN" { return None }
        let (p1, p2) = (self.p(i, o.t1, o.c1), self.p(i, o.t2, o.c2)); let d1 = o.c1 as u32;
        let a = || self.o(i, o.t1, o.o1, o.c1); let b = || self.o(i, o.t2, o.o2, o.c2);
        let va = |x: String| format!("if (EXPECTED({x})) goto L{s};");
        let lib = temp(o.t1) as u8 | (temp(o.t2) as u8) << 1; let res = if o.tr == 0 { 0 } else { r };
        let t_ = if temp(o.t1) { "_t" } else { "" };
        Some(match n {
            "NOP" => format!("goto L{s};\n"),
            "JMP" => { let d = self.saltos(i)[0]; if d <= i { format!("if (!INTERRUMPE()) goto L{d};") } else { format!("goto L{d};\n") } }
            "JMPZ" | "JMPNZ" if o.t1 != K => {
                let d = self.saltos(i)[0]; let (si, no) = if n == "JMPZ" { (s, d) } else { (d, s) };
                let g = if d <= i { "if (!INTERRUMPE()) " } else { "" }; let min = if temp(o.t1) { "" } else { " && t != IS_UNDEF" };
                format!("{g}{{ uint32_t t = Z_TYPE_INFO_P({p1}); if (t == IS_TRUE) goto L{si}; if (EXPECTED(t < IS_TRUE){min}) goto L{no}; int r = r_verdad{t_}({d1}); if (EXPECTED(r >= 0)) {{ if (r) goto L{si}; goto L{no}; }} }}")
            }
            "JMPZ_EX" | "JMPNZ_EX" if o.t1 != K => {
                let d = self.saltos(i)[0]; let (si, no) = if n == "JMPZ_EX" { (s, d) } else { (d, s) };
                format!("{{ int r = r_verdad{t_}({d1}); if (EXPECTED(r >= 0)) {{ ZVAL_BOOL(V({r}), r); if (r) goto L{si}; goto L{no}; }} }}")
            }
            "BOOL" | "BOOL_NOT" if o.t1 != K => format!("{{ int r = r_verdad{t_}({d1}); if (EXPECTED(r >= 0)) {{ ZVAL_BOOL(V({r}), {}r); goto L{s}; }} }}", if n == "BOOL_NOT" { "!" } else { "" }),
            "IS_SMALLER" | "IS_SMALLER_OR_EQUAL" => self.cond(i, o, format!("c_menor({}, {}, {})", a(), b(), (n != "IS_SMALLER") as u8)),
            "IS_IDENTICAL" | "IS_NOT_IDENTICAL" => {
                let (ik, tk, tv, cv, pk) = if o.t2 == K { (o.o2, o.t2, o.t1, o.c1, &p2) } else { (o.o1, o.t1, o.t2, o.c2, &p1) };
                let exp = if tk == K && tv == CV { let v = format!("V({cv})"); match &self.f.lits[ik as usize] {
                    Lit::Otro(t) if *t >= 1 && *t <= 3 => format!("({{ int t = tipo_de({v}); t == IS_UNDEF ? -1 : t == {t}; }})"),
                    Lit::Ent(x) if *x != i64::MIN => format!("({{ uint32_t t = Z_TYPE_P({v}); t == IS_LONG ? Z_LVAL_P({v}) == {x}L : t == IS_REFERENCE || t == IS_UNDEF ? -1 : 0; }})"),
                    Lit::Txt(_) => format!("r_ident_txt({cv}, {pk})"), _ => format!("r_ident({p1}, {p2}, 0)") } }
                    else if let Some(x) = if tk == K && tv != K { self.entero(ik) } else { None } { format!("({{ zval *t = V({cv}); Z_TYPE_P(t) == IS_LONG ? Z_LVAL_P(t) == {x}L : r_ident({p1}, {p2}, {lib}); }})") }   // un temporal contra un entero: $i % $j === 0
                    else { format!("r_ident({p1}, {p2}, {lib})") };
                self.cond(i, o, if n == "IS_NOT_IDENTICAL" { format!("({{ int q = {exp}; q < 0 ? q : !q; }})") } else { exp })
            }
            "IS_EQUAL" | "IS_NOT_EQUAL" => {
                let num = |t: u32, x: i64| t == K && matches!(self.f.lits[x as usize], Lit::Ent(_) | Lit::Dec(_));   // contra un numero literal, en linea
                let e = if num(o.t1, o.o1) || num(o.t2, o.o2) { format!("({{ opn a = {}, b = {}; a.t == IS_LONG && b.t == IS_LONG ? a.l == b.l : (a.t == IS_LONG || a.t == IS_DOUBLE) && (b.t == IS_LONG || b.t == IS_DOUBLE) ? DE(a) == DE(b) : r_igual({p1}, {p2}, {lib}); }})", a(), b()) } else { format!("r_igual({p1}, {p2}, {lib})") };
                self.cond(i, o, if n == "IS_EQUAL" { e } else { format!("({{ int q = {e}; q < 0 ? q : !q; }})") })
            }
            "TYPE_CHECK" if o.t1 != K => self.cond(i, o, if temp(o.t1) { format!("r_tipo_t({d1}, {}u)", o.ext) } else { format!("({{ int t = tipo_de({p1}); t == IS_UNDEF || t >= IS_RESOURCE ? -1 : ({}u >> t) & 1; }})", o.ext) }),
            "ISSET_ISEMPTY_CV" => self.cond(i, o, if o.ext & 1 == 0 { format!("tipo_de(V({d1})) > IS_NULL") } else { format!("r_vacio({d1})") }),
            "ADD" | "SUB" | "MUL" => {
                let (f, c) = match n { "ADD" => ("add", "+"), "SUB" => ("sub", "-"), _ => ("mul", "*") };
                format!("{{ opn a = {}, b = {}; zend_long z; if (EXPECTED(a.t == IS_LONG && b.t == IS_LONG)) {{ if (EXPECTED(!__builtin_s{f}l_overflow(a.l, b.l, &z))) {{ ZVAL_LONG(V({r}), z); goto L{s}; }} }} else if (a.t == IS_DOUBLE && b.t == IS_DOUBLE) {{ ZVAL_DOUBLE(V({r}), DBL(a) {c} DBL(b)); goto L{s}; }}{} }}", a(), b(),
                    if o.t1 == K || o.t2 == K { format!(" else if ((a.t == IS_LONG || a.t == IS_DOUBLE) && (b.t == IS_LONG || b.t == IS_DOUBLE)) {{ ZVAL_DOUBLE(V({r}), DE(a) {c} DE(b)); goto L{s}; }}") } else { String::new() })
            }
            "BW_AND" | "BW_OR" | "BW_XOR" => format!("{{ opn a = {}, b = {}; if (EXPECTED(a.t == IS_LONG && b.t == IS_LONG)) {{ ZVAL_LONG(V({r}), a.l {} b.l); goto L{s}; }} }}", a(), b(), match n { "BW_AND" => "&", "BW_OR" => "|", _ => "^" }),
            // Con -1 el procesador falla en el minimo entero y con 0 hay excepcion: las dos cosas, a Zend.
            "MOD" => format!("{{ opn a = {}, b = {}; if (EXPECTED(a.t == IS_LONG && b.t == IS_LONG && (zend_ulong) b.l + 1 > 1)) {{ ZVAL_LONG(V({r}), a.l % b.l); goto L{s}; }} }}", a(), b()),
            "DIV" => format!("{{ opn a = {}, b = {}; if (a.t == IS_DOUBLE && b.t == IS_DOUBLE && DBL(b) != 0) {{ ZVAL_DOUBLE(V({r}), DBL(a) / DBL(b)); goto L{s}; }} if (a.t == IS_LONG && b.t == IS_LONG && (zend_ulong) b.l + 1 > 1) {{ if (a.l % b.l == 0) ZVAL_LONG(V({r}), a.l / b.l); else ZVAL_DOUBLE(V({r}), (double) a.l / (double) b.l); goto L{s}; }}{} }}", a(), b(),
                if o.t1 == K || o.t2 == K { format!(" if (((a.t == IS_LONG && b.t == IS_DOUBLE) || (a.t == IS_DOUBLE && b.t == IS_LONG)) && DE(b) != 0) {{ ZVAL_DOUBLE(V({r}), DE(a) / DE(b)); goto L{s}; }}") } else { String::new() }),
            "SL" | "SR" => format!("{{ opn a = {}, b = {}; if (EXPECTED(a.t == IS_LONG && b.t == IS_LONG && (zend_ulong) b.l < 64)) {{ ZVAL_LONG(V({r}), {}); goto L{s}; }} }}", a(), b(), if n == "SL" { "(zend_long) ((zend_ulong) a.l << b.l)" } else { "a.l >> b.l" }),
            "BW_NOT" if o.t1 != K => format!("{{ opn a = {}; if (EXPECTED(a.t == IS_LONG)) {{ ZVAL_LONG(V({r}), ~a.l); goto L{s}; }} }}", a()),
            // (int) y (float): 4 = IS_LONG, 5 = IS_DOUBLE. Un decimal que no cabe en un entero, o NaN, avisa: a Zend.
            "CAST" if o.t1 != K && o.ext == 4 => format!("{{ opn a = {}; if (a.t == IS_LONG) {{ ZVAL_LONG(V({r}), a.l); goto L{s}; }} if (a.t == IS_DOUBLE && DBL(a) == DBL(a) && ZEND_DOUBLE_FITS_LONG(DBL(a))) {{ ZVAL_LONG(V({r}), (zend_long) DBL(a)); goto L{s}; }} }}", a()),
            "CAST" if o.t1 != K && o.ext == 5 => format!("{{ opn a = {}; if (a.t == IS_DOUBLE || a.t == IS_LONG) {{ ZVAL_DOUBLE(V({r}), DE(a)); goto L{s}; }} }}", a()),
            "PRE_INC" | "PRE_DEC" | "POST_INC" | "POST_DEC" if o.t1 == CV => {
                let (op, lim) = if n.ends_with("INC") { ("++", "ZEND_LONG_MAX") } else { ("--", "ZEND_LONG_MIN") };
                let res = if o.tr == 0 { String::new() } else { format!("ZVAL_LONG(V({r}), Z_LVAL_P(v));") };
                let (pre, post) = if n.starts_with("PRE") { (String::new(), res) } else { (res, String::new()) };
                format!("{{ zval *v = {p1}; if (EXPECTED(Z_TYPE_P(v) == IS_LONG && Z_LVAL_P(v) != {lim})) {{ {pre} Z_LVAL_P(v){op}; {post} goto L{s}; }} }}")
            }
            // o.ext: 1 +, 2 -, 3 *, 4 /, 5 %, 6 <<, 7 >>, 9 |, 10 &, 11 ^
            "ASSIGN_OP" if o.t1 == CV && matches!(o.ext, 1..=7 | 9..=11) => {
                let rl = if o.tr == 0 { String::new() } else { format!("ZVAL_LONG(V({r}), z);") }; let rd = if o.tr == 0 { String::new() } else { format!("ZVAL_DOUBLE(V({r}), Z_DVAL_P(v));") };
                let ent = match o.ext { 1 => "!__builtin_saddl_overflow(Z_LVAL_P(v), b.l, &z)", 2 => "!__builtin_ssubl_overflow(Z_LVAL_P(v), b.l, &z)", 3 => "!__builtin_smull_overflow(Z_LVAL_P(v), b.l, &z)",
                    4 => "(zend_ulong) b.l + 1 > 1 && Z_LVAL_P(v) % b.l == 0 && (z = Z_LVAL_P(v) / b.l, 1)", 5 => "(zend_ulong) b.l + 1 > 1 && (z = Z_LVAL_P(v) % b.l, 1)",
                    6 => "(zend_ulong) b.l < 64 && (z = (zend_long) ((zend_ulong) Z_LVAL_P(v) << b.l), 1)", 7 => "(zend_ulong) b.l < 64 && (z = Z_LVAL_P(v) >> b.l, 1)", 9 => "(z = Z_LVAL_P(v) | b.l, 1)", 10 => "(z = Z_LVAL_P(v) & b.l, 1)", _ => "(z = Z_LVAL_P(v) ^ b.l, 1)" };
                let dec = match o.ext { 1..=3 => format!(" else if (Z_TYPE_P(v) == IS_DOUBLE && (b.t == IS_DOUBLE || b.t == IS_LONG)) {{ Z_DVAL_P(v) {}= DE(b); {rd} goto L{s}; }}", ["+", "-", "*"][o.ext as usize - 1]),
                    4 => format!(" else if (Z_TYPE_P(v) == IS_DOUBLE && (b.t == IS_DOUBLE || b.t == IS_LONG) && DE(b) != 0) {{ Z_DVAL_P(v) /= DE(b); {rd} goto L{s}; }}"), _ => String::new() };
                format!("{{ zval *v = {p1}; opn b = {}; zend_long z; if (EXPECTED(Z_TYPE_P(v) == IS_LONG && b.t == IS_LONG)) {{ if (EXPECTED({ent})) {{ Z_LVAL_P(v) = z; {rl} goto L{s}; }} }}{dec} }}", b())
            }
            "QM_ASSIGN" => match o.t1 { K if self.simple(o.o1) => format!("lit(V({r}), {p1}); goto L{s};\n"), K => format!("ZVAL_COPY(V({r}), {p1}); goto L{s};\n"), TMP => format!("ZVAL_COPY_VALUE(V({r}), {p1}); goto L{s};\n"), CV => va(format!("r_copia_cv({d1}, {r})")), _ => va(format!("r_copia_var({d1}, {r})")) },
            "ASSIGN" if o.t1 == CV => { let f = match o.t2 { K => "k", CV => "cv", _ => "t" };
                format!("if (EXPECTED(r_asig_{f}({d1}, {}))) {{ {} goto L{s}; }}", self.d(i, o.t2, o.c2), if o.tr == 0 { String::new() } else { format!("ZVAL_COPY(V({r}), {p1});") }) }
            "RECV" => format!("if (EXPECTED({} <= ZEND_CALL_NUM_ARGS(X)) && EXPECTED({}u & (1u << Z_TYPE_P(V({r}))))) goto L{s};", o.c1, o.c2 as u32),
            "RECV_INIT" if self.simple(o.o2) => va(format!("r_recvi({r}, {p2}, {})", o.c1)),
            "VERIFY_RETURN_TYPE" if o.t1 != 0 && o.t1 != K => va(format!("r_vret({d1})")),
            "SEND_VAL" if o.t2 != K => { let f = if o.t1 != K { "ZVAL_COPY_VALUE" } else if self.simple(o.o1) { "lit" } else { "ZVAL_COPY" }; format!("{f}(ZEND_CALL_VAR(X->call, {r}), {p1}); goto L{s};\n") }
            "SEND_VAL_EX" if o.t2 != K => va(if o.t1 == K { format!("r_send_k_ex({p1}, {r}, {})", o.c2) } else { format!("r_send_t_ex({d1}, {r}, {})", o.c2) }),
            "SEND_VAR" if o.t2 != K => va(format!("r_send_{}({d1}, {r})", if o.t1 == CV { "cv" } else { "t" })),
            "SEND_VAR_EX" if o.t2 != K => va(format!("r_send_{}_ex({d1}, {r}, {})", if o.t1 == CV { "cv" } else { "t" }, o.c2)),
            "INIT_FCALL" => va(format!("r_init({r}, {d1}, {})", o.ext)),
            "INIT_FCALL_BY_NAME" | "INIT_NS_FCALL_BY_NAME" => va(format!("r_init_nom({r}, {})", o.ext)),
            "INIT_METHOD_CALL" if o.t2 == K && o.t1 != K => va(match o.t1 { 0 => format!("r_met_this({r}, {})", o.ext), CV => format!("r_met_cv({d1}, {r}, {})", o.ext), _ => format!("r_met_t({d1}, {r}, {})", o.ext) }),
            "INIT_STATIC_METHOD_CALL" if o.t1 == K && o.t2 == K => va(format!("r_met_est({r}, {})", o.ext)),
            // Estas ya recurren a Zend por dentro cuando hace falta.
            "DO_ICALL" | "DO_UCALL" | "DO_FCALL" | "DO_FCALL_BY_NAME" => format!("if (EXPECTED(r_{}(B + {i}, {res}, {h}))) goto L{s}; return;\n", match n { "DO_ICALL" => "do_icall", "DO_UCALL" => "do_ucall", _ => "do_fcall" }),
            "RETURN" => format!("r_ret_{}(B + {i}, {}, {h}); return;\n", match o.t1 { K => "k", CV => "cv", _ => "t" }, self.d(i, o.t1, o.c1)),
            "FETCH_DIM_R" | "FETCH_DIM_IS" | "FETCH_LIST_R" | "ISSET_ISEMPTY_DIM_OBJ" if o.t2 != 0 && !(o.t1 == K && o.t2 == K) => {
                let op = match n { "FETCH_DIM_IS" => 's', "ISSET_ISEMPTY_DIM_OBJ" => if o.ext & 1 == 0 { 'i' } else { 'v' }, _ => 'r' };
                let mc = match o.t1 { K => 'k', CV => 'c', _ if n == "FETCH_LIST_R" => 'c', _ => 't' };
                let (mk, k) = match o.t2 { K => if let Some(k) = self.entero(o.o2) { ('l', format!("{k}L")) } else if self.texto(o.o2) { ('s', p2) } else { return None }, CV => ('v', o.c2.to_string()), _ => ('t', o.c2.to_string()) };
                let ll = format!("r_dim_{op}{mc}{mk}({}, {k}, {})", self.d(i, o.t1, o.c1), if matches!(op, 'i' | 'v') { 0 } else { r });
                if matches!(op, 'i' | 'v') { self.cond(i, o, ll) } else { va(ll) }
            }
            "FETCH_OBJ_R" | "FETCH_OBJ_IS" if o.t2 == K && o.t1 != K => va(match o.t1 { 0 => format!("r_obj_this({}, {r})", o.ext & !1), CV => format!("r_obj_cv({d1}, {}, {r})", o.ext & !1), _ => format!("r_obj_t({d1}, {}, {r})", o.ext & !1) }),
            "ISSET_ISEMPTY_PROP_OBJ" if o.t2 == K && o.t1 != K => self.cond(i, o, format!("r_iobj{t_}({}, {}, {})", if o.t1 == 0 { 0 } else { d1 }, o.ext & !1, o.ext & 1)),
            "ASSIGN_OBJ" if o.t2 == K && o.tr == 0 && (o.t1 == 0 || o.t1 == CV) && i + 2 < self.f.ops.len() => { let d = &self.f.ops[i + 1];
                format!("if (EXPECTED(r_aobj_{}({}, {}, {}))) goto L{};", match d.t1 { K => "k", CV => "cv", _ => "t" }, if o.t1 == 0 { 0 } else { d1 }, o.ext, self.d(i + 1, d.t1, d.c1), i + 2) }
            // $a[clave] = valor: la instruccion siguiente (OP_DATA) trae el valor; si el camino rapido no puede, Zend hace las dos.
            "ASSIGN_DIM" if o.t1 == CV && o.tr == 0 && i + 2 < self.f.ops.len() && matches!(self.f.ops[i + 1].t1, K | CV | TMP) => { let d = &self.f.ops[i + 1];
                let (mk, k) = match o.t2 { K => if let Some(k) = self.entero(o.o2) { ('l', format!("{k}L")) } else if self.texto(o.o2) { ('s', p2) } else { return None }, CV => ('v', o.c2.to_string()), TMP => ('t', o.c2.to_string()), _ => return None };
                format!("if (EXPECTED(r_adim_{mk}{}({d1}, {k}, {}))) goto L{};", match d.t1 { K => 'k', CV => 'c', _ => 't' }, self.d(i + 1, d.t1, d.c1), i + 2) }
            "FETCH_THIS" => format!("if (EXPECTED(Z_TYPE(X->This) == IS_OBJECT)) {{ ZVAL_OBJ_COPY(V({r}), Z_OBJ(X->This)); goto L{s}; }}"),
            "FETCH_CONSTANT" => format!("{{ zend_constant *c = CACHE({}); if (EXPECTED(c != NULL) && EXPECTED(!((uintptr_t) c & 1))) {{ ZVAL_COPY_OR_DUP(V({r}), &c->value); goto L{s}; }} }}", o.ext),
            "FETCH_CLASS_CONSTANT" if o.t2 == K && o.t1 == K => format!("{{ zval *c = CACHE({} + 8); if (EXPECTED(c != NULL)) {{ ZVAL_COPY_OR_DUP(V({r}), c); goto L{s}; }} }}", o.ext),
            "FETCH_CLASS_CONSTANT" if o.t2 == K && o.t1 == 0 && matches!(o.c1 & 15, 1 | 3) => va(format!("r_ccl({}, {}, {r})", if o.c1 & 15 == 1 { "X->func->common.scope" } else { "(Z_TYPE(X->This) == IS_OBJECT ? Z_OBJCE(X->This) : Z_CE(X->This))" }, o.ext)),
            "COALESCE" if o.t1 != K => { let d = self.saltos(i)[0];
                if o.t1 == CV { format!("if (r_coal_cv({d1}, {r})) goto L{d}; goto L{s};\n") } else { format!("{{ zval *v = {p1}; if (EXPECTED(!Z_ISREF_P(v))) {{ if (Z_TYPE_P(v) > IS_NULL) {{ ZVAL_COPY_VALUE(V({r}), v); goto L{d}; }} goto L{s}; }} }}") } }
            "FREE" => va(format!("!Z_REFCOUNTED_P({p1}) || r_free({d1})")),
            "FE_FREE" => va(format!("Z_TYPE_P({p1}) == IS_ARRAY && r_free({d1})")),
            "FE_RESET_R" => match o.t1 { CV => va(format!("r_fer_cv({d1}, {r})")), _ => format!("if (EXPECTED(Z_TYPE_P({p1}) == IS_ARRAY)) {{ {}(V({r}), {p1}); Z_FE_POS_P(V({r})) = 0; goto L{s}; }}", if o.t1 == K { "ZVAL_COPY" } else { "ZVAL_COPY_VALUE" }) },
            "FE_FETCH_R" => { let d = self.saltos(i)[0]; let t = if o.t2 == CV { "" } else { "t" };
                let ll = if o.tr == 0 { format!("r_fe{t}({d1}, {})", o.c2) } else { format!("r_fek{t}({d1}, {}, {r})", o.c2) };
                format!("{{ int r = {ll}; if (EXPECTED(r > 0)) goto L{s}; if (r == 0) goto L{d}; }}") }
            "STRLEN" if o.t1 == CV => format!("if (EXPECTED(Z_TYPE_P({p1}) == IS_STRING)) {{ ZVAL_LONG(V({r}), Z_STRLEN_P({p1})); goto L{s}; }}"),
            "COUNT" if o.t1 == CV => va(format!("r_count({d1}, {r})")),
            _ => return None,
        })
    }
}
