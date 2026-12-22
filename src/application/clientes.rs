use super::Aplicacao;
use super::cadastros::exigir_nome;
use crate::domain::Id;
use crate::domain::cliente::Cliente;
use crate::domain::texto::{formatar_telefone, normalizar, so_digitos};
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::cliente as repositorio;

impl Aplicacao {
    pub fn clientes(&self) -> Resultado<Vec<Cliente>> {
        let mut lista = repositorio::listar(&self.conexao)?;
        lista.sort_by_cached_key(|c| normalizar(&c.nome));
        Ok(lista)
    }

    pub fn salvar_cliente(&mut self, cliente: &Cliente) -> Resultado<Id> {
        let cliente = Cliente {
            nome: exigir_nome(&cliente.nome)?,
            telefone: formatar_telefone(&cliente.telefone),
            ..cliente.clone()
        };
        let telefone = so_digitos(&cliente.telefone);
        let tx = self.conexao.transaction()?;
        if !telefone.is_empty()
            && let Some(outro) = repositorio::listar(&tx)?
                .into_iter()
                .find(|c| c.id != cliente.id && so_digitos(&c.telefone) == telefone)
        {
            let situacao = if outro.ativo { "" } else { " (inativo)" };
            return invalido(format!("Este telefone já é de {}{situacao}.", outro.nome));
        }
        let id = repositorio::salvar(&tx, &cliente)?;
        tx.commit()?;
        Ok(id)
    }
}
