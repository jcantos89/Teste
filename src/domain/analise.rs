//! Padrões de movimento e observações em texto para o dashboard.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate, Weekday};

use super::data::nome_do_dia;
use super::dinheiro::Dinheiro;
use super::financeiro::{Desempenho, variacao};
use super::percentual::Percentual;

pub const SEMANA: [Weekday; 7] =
    [Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri, Weekday::Sat, Weekday::Sun];

/// Vendas concluídas em uma hora de um dia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VendasDaHora {
    pub data: NaiveDate,
    pub hora: u32,
    pub pedidos: i64,
    pub total: Dinheiro,
    /// Custo dos ingredientes.
    pub custo: Dinheiro,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiaLucrativo {
    pub data: NaiveDate,
    pub pedidos: i64,
    /// Vendas menos ingredientes. O aluguel pago no dia não o torna um dia ruim.
    pub lucro: Dinheiro,
}

/// Os dias que mais deixaram dinheiro, do melhor para o pior.
pub fn dias_mais_lucrativos(vendas: &[VendasDaHora], quantos: usize) -> Vec<DiaLucrativo> {
    let mut dias: BTreeMap<NaiveDate, DiaLucrativo> = BTreeMap::new();
    for v in vendas {
        let dia =
            dias.entry(v.data).or_insert(DiaLucrativo { data: v.data, pedidos: 0, lucro: Dinheiro::ZERO });
        dia.pedidos += v.pedidos;
        dia.lucro += v.total - v.custo;
    }
    let mut lista: Vec<DiaLucrativo> = dias.into_values().filter(|d| d.lucro > Dinheiro::ZERO).collect();
    lista.sort_by_key(|d| (Reverse(d.lucro), Reverse(d.data)));
    lista.truncate(quantos);
    lista
}

/// Venda média de cada dia da semana, de segunda a domingo, entre as duas datas.
/// Dias sem venda entram na média: a pizzaria estava aberta ou perdeu o dia.
pub fn media_por_dia_da_semana(vendas: &[VendasDaHora], de: NaiveDate, ate: NaiveDate) -> [Dinheiro; 7] {
    let mut dias = [0_usize; 7];
    for dia in de.iter_days().take_while(|d| *d <= ate) {
        dias[dia.weekday().num_days_from_monday() as usize] += 1;
    }
    let mut totais = [Dinheiro::ZERO; 7];
    for v in vendas.iter().filter(|v| v.data >= de && v.data <= ate) {
        totais[v.data.weekday().num_days_from_monday() as usize] += v.total;
    }
    std::array::from_fn(|i| totais[i].dividido_por(dias[i]))
}

/// Pedidos por dia da semana e hora.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapaDeCalor {
    /// Horas com movimento, em ordem de expediente: a madrugada vem depois da noite.
    pub horas: Vec<u32>,
    /// Uma linha por dia, de segunda a domingo, com um valor por hora.
    pub pedidos: [Vec<i64>; 7],
}

/// O expediente "começa" às 5h, para 0h e 1h ficarem depois de 23h.
const INICIO_DO_EXPEDIENTE: u32 = 5;

impl MapaDeCalor {
    pub fn de(vendas: &[VendasDaHora]) -> Self {
        let posicao = |hora: u32| (hora + 24 - INICIO_DO_EXPEDIENTE) % 24;
        let posicoes = || vendas.iter().filter(|v| v.pedidos > 0).map(|v| posicao(v.hora));
        let (Some(primeira), Some(ultima)) = (posicoes().min(), posicoes().max()) else {
            return Self::default();
        };
        let horas: Vec<u32> = (primeira..=ultima).map(|p| (p + INICIO_DO_EXPEDIENTE) % 24).collect();
        let mut pedidos: [Vec<i64>; 7] = std::array::from_fn(|_| vec![0; horas.len()]);
        for v in vendas.iter().filter(|v| v.pedidos > 0) {
            let coluna = (posicao(v.hora) - primeira) as usize;
            pedidos[v.data.weekday().num_days_from_monday() as usize][coluna] += v.pedidos;
        }
        Self { horas, pedidos }
    }

    pub fn maximo(&self) -> i64 {
        self.pedidos.iter().flatten().copied().max().unwrap_or(0)
    }

    fn hora_de_pico(&self) -> Option<u32> {
        let total = |i: usize| self.pedidos.iter().filter_map(|linha| linha.get(i)).sum::<i64>();
        (0..self.horas.len()).max_by_key(|&i| (total(i), Reverse(i))).map(|i| self.horas[i])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tom {
    Bom,
    Neutro,
    Alerta,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observacao {
    pub tom: Tom,
    pub texto: String,
}

impl Observacao {
    fn nova(tom: Tom, texto: String) -> Self {
        Self { tom, texto }
    }
}

/// Números que alimentam as observações.
#[derive(Debug, Clone, Default)]
pub struct Situacao {
    pub media_semana: [Dinheiro; 7],
    pub mapa: MapaDeCalor,
    /// Dias entre a primeira venda e hoje.
    pub dias_de_historico: i64,
    /// Do dia 1 até hoje, e o mesmo trecho do mês passado.
    pub mes: Desempenho,
    pub mes_passado: Desempenho,
    pub mais_vendido: Option<String>,
    pub estoque_baixo: usize,
    pub precos_a_revisar: usize,
    pub despesas_atrasadas: Dinheiro,
    pub fiado: Dinheiro,
    /// Aviso sobre o limite anual de quem é MEI.
    pub limite_mei: Option<String>,
}

/// Duas semanas: menos que isso, um dia atípico viraria "padrão".
const HISTORICO_MINIMO: i64 = 14;

/// Frases curtas, com o que pede ação primeiro.
pub fn observar(s: &Situacao) -> Vec<Observacao> {
    let mut lista = Vec::new();
    let plural =
        |n: usize, um: &str, varios: &str| if n == 1 { um.to_owned() } else { format!("{n} {varios}") };
    if let Some(aviso) = &s.limite_mei {
        lista.push(Observacao::nova(Tom::Alerta, aviso.clone()));
    }
    if s.despesas_atrasadas > Dinheiro::ZERO {
        let texto = format!("Há {} em despesas atrasadas neste mês.", s.despesas_atrasadas);
        lista.push(Observacao::nova(Tom::Alerta, texto));
    }
    if s.estoque_baixo > 0 {
        let quantos = plural(s.estoque_baixo, "1 insumo está", "insumos estão");
        lista.push(Observacao::nova(Tom::Alerta, format!("{quantos} com estoque baixo.")));
    }
    if s.precos_a_revisar > 0 {
        let quantos = plural(s.precos_a_revisar, "1 produto mudou", "produtos mudaram");
        lista.push(Observacao::nova(Tom::Alerta, format!("{quantos} de custo. Revise o preço em Produtos.")));
    }
    if let Some(v) = variacao(s.mes.vendas, s.mes_passado.vendas) {
        let (tom, verbo) =
            if v >= Percentual::ZERO { (Tom::Bom, "subiram") } else { (Tom::Alerta, "caíram") };
        let texto = format!("As vendas {verbo} {} em relação ao mesmo período do mês passado.", v.absoluto());
        lista.push(Observacao::nova(tom, texto));
    }
    if let (Some(atual), Some(anterior)) = (s.mes.margem_bruta(), s.mes_passado.margem_bruta()) {
        let diferenca = Percentual::de_centesimos(atual.centesimos() - anterior.centesimos());
        // Menos de um ponto é oscilação normal.
        if diferenca.absoluto() >= Percentual::de_centesimos(100) {
            let (tom, verbo) =
                if diferenca > Percentual::ZERO { (Tom::Bom, "subiu") } else { (Tom::Alerta, "caiu") };
            let texto = format!(
                "A margem depois dos ingredientes {verbo} de {anterior} para {atual} em relação ao mês passado."
            );
            lista.push(Observacao::nova(tom, texto));
        }
    }
    if s.dias_de_historico >= HISTORICO_MINIMO {
        let dias = || SEMANA.into_iter().zip(s.media_semana).filter(|(_, m)| *m > Dinheiro::ZERO);
        if let Some((dia, media)) = dias().max_by_key(|(_, media)| *media) {
            let texto = format!("{} é seu dia mais forte: {media} em média.", nome_do_dia(dia));
            lista.push(Observacao::nova(Tom::Bom, texto));
            // Muito abaixo do melhor é dia em que a loja não abre, não dia fraco.
            if let Some((fraco, media)) = dias()
                .filter(|(_, m)| m.centavos() * 10 >= media.centavos())
                .min_by_key(|(_, m)| *m)
                .filter(|(d, _)| *d != dia)
            {
                let texto =
                    format!("{} é o mais fraco: {media} em média. Que tal uma promoção?", nome_do_dia(fraco));
                lista.push(Observacao::nova(Tom::Neutro, texto));
            }
        }
        if let Some(hora) = s.mapa.hora_de_pico() {
            let texto = format!("O horário de pico é entre {hora}h e {}h.", (hora + 1) % 24);
            lista.push(Observacao::nova(Tom::Neutro, texto));
        }
    }
    if let Some(nome) = &s.mais_vendido {
        lista.push(Observacao::nova(Tom::Neutro, format!("O mais vendido do mês é {nome}.")));
    }
    if s.fiado > Dinheiro::ZERO {
        lista.push(Observacao::nova(Tom::Neutro, format!("Você tem {} a receber no fiado.", s.fiado)));
    }
    lista
}

#[cfg(test)]
mod testes {
    use super::*;

    const fn c(centavos: i64) -> Dinheiro {
        Dinheiro::de_centavos(centavos)
    }

    fn v(data: &str, hora: u32, pedidos: i64, total: i64, custo: i64) -> VendasDaHora {
        VendasDaHora { data: data.parse().unwrap(), hora, pedidos, total: c(total), custo: c(custo) }
    }

    /// 2026-12-04, 11 e 18 são sextas.
    fn vendas() -> Vec<VendasDaHora> {
        vec![
            v("2026-12-04", 20, 5, 50_000, 20_000),
            v("2026-12-04", 23, 1, 10_000, 4_000),
            v("2026-12-11", 20, 4, 40_000, 39_000),
            v("2026-12-12", 0, 2, 20_000, 5_000),
        ]
    }

    #[test]
    fn dias_lucrativos_descontam_ingredientes() {
        let dias = dias_mais_lucrativos(&vendas(), 2);
        let resumo: Vec<_> = dias.iter().map(|d| (d.data.day(), d.pedidos, d.lucro)).collect();
        assert_eq!(resumo, [(4, 6, c(36_000)), (12, 2, c(15_000))]);
    }

    #[test]
    fn media_conta_dias_sem_venda() {
        let media =
            media_por_dia_da_semana(&vendas(), "2026-12-04".parse().unwrap(), "2026-12-18".parse().unwrap());
        assert_eq!(media[4], c(33_333)); // R$ 1.000 em três sextas
        assert_eq!(media[5], c(10_000)); // R$ 200 em dois sábados
        assert_eq!(media[0], Dinheiro::ZERO);
    }

    #[test]
    fn mapa_poe_a_madrugada_depois_da_noite() {
        let mapa = MapaDeCalor::de(&vendas());
        assert_eq!(mapa.horas, [20, 21, 22, 23, 0]);
        assert_eq!(mapa.pedidos[4], [9, 0, 0, 1, 0]);
        assert_eq!(mapa.pedidos[5], [0, 0, 0, 0, 2]);
        assert_eq!((mapa.maximo(), mapa.hora_de_pico()), (9, Some(20)));
        assert_eq!(MapaDeCalor::de(&[]).hora_de_pico(), None);
    }

    fn textos(s: &Situacao) -> String {
        observar(s).into_iter().map(|o| o.texto).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn observacoes_em_portugues() {
        let desempenho =
            |vendas, custo| Desempenho { vendas: c(vendas), custo: c(custo), ..Desempenho::default() };
        let mut media_semana = [Dinheiro::ZERO; 7];
        (media_semana[4], media_semana[1], media_semana[0]) = (c(90_000), c(20_000), c(500));
        let s = Situacao {
            media_semana,
            mapa: MapaDeCalor::de(&vendas()),
            dias_de_historico: 30,
            mes: desempenho(80_000, 40_000),
            mes_passado: desempenho(100_000, 40_000),
            estoque_baixo: 1,
            ..Situacao::default()
        };
        let texto = textos(&s);
        for esperado in [
            "1 insumo está com estoque baixo.",
            "As vendas caíram 20,00%",
            "caiu de 60,00% para 50,00%",
            "Sexta-feira é seu dia mais forte: R$ 900,00 em média.",
            "Terça-feira é o mais fraco",
            "entre 20h e 21h",
        ] {
            assert!(texto.contains(esperado), "faltou \"{esperado}\" em:\n{texto}");
        }
        // Com pouco histórico não se fala em padrão; sem nada, não há o que dizer.
        assert!(!textos(&Situacao { dias_de_historico: 5, ..s }).contains("Sexta"));
        assert_eq!(textos(&Situacao::default()), "");
    }
}
