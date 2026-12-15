// Travas que nao deixam o mod parar por causa de uma falha em outro lugar.
//
// Um Mutex ou RwLock fica "envenenado" quando uma thread falha (panic) segurando-o, e dai em diante todo
// `lock().unwrap()` falha tambem, em cascata, e o mod inteiro deixa de responder. Aqui o dado e usado mesmo
// assim: o que guardamos nas travas e simples (listas, contadores, estados de tecla e de mira), e um valor
// meio atualizado e melhor do que parar tudo. O uso e o mesmo de antes, `MINHA_TRAVA.guard()` no lugar de
// `MINHA_TRAVA.lock().unwrap()` (e `read_guard()` e `write_guard()` para as RwLock).
use std::sync::{Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub trait MutexExt<T> {
    fn guard(&self) -> MutexGuard<'_, T>;
}

impl<T> MutexExt<T> for Mutex<T> {
    fn guard(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub trait RwLockExt<T> {
    fn read_guard(&self) -> RwLockReadGuard<'_, T>;
    fn write_guard(&self) -> RwLockWriteGuard<'_, T>;
}

impl<T> RwLockExt<T> for RwLock<T> {
    fn read_guard(&self) -> RwLockReadGuard<'_, T> {
        self.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write_guard(&self) -> RwLockWriteGuard<'_, T> {
        self.write().unwrap_or_else(PoisonError::into_inner)
    }
}
