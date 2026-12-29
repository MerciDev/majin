-- Sincronización de Majin: un archivo cifrado por equipo, que solo ve su dueño.
create table public.equipos (
  usuario uuid not null default auth.uid() references auth.users (id) on delete cascade,
  equipo text not null check (length(equipo) between 1 and 64),
  archivo text not null check (octet_length(archivo) <= 4194304),
  cambiado timestamptz not null default now(),
  primary key (usuario, equipo)
);

alter table public.equipos enable row level security;
revoke all on public.equipos from anon, authenticated;
grant select, insert, update, delete on public.equipos to authenticated;

create policy "cada uno lo suyo" on public.equipos for all to authenticated
  using ((select auth.uid()) = usuario) with check ((select auth.uid()) = usuario);

-- La hora la pone el servidor, y hay un tope de equipos por cuenta.
create function public.equipo_guardado() returns trigger language plpgsql set search_path = '' as $$
begin
  new.cambiado := now();
  if tg_op = 'INSERT' and (select count(*) from public.equipos e where e.usuario = new.usuario and e.equipo <> new.equipo) >= 20 then
    raise exception 'demasiados equipos';
  end if;
  return new;
end $$;

create trigger equipo_guardado before insert or update on public.equipos
  for each row execute function public.equipo_guardado();
