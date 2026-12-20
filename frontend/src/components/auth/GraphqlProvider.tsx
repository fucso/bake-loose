import { useState, type ReactNode } from 'react'
import { Provider, type Client } from 'urql'
import { useAuth } from '@/lib/auth'

const ClientScope = ({
  createClient,
  children,
}: {
  createClient: () => Client
  children: ReactNode
}) => {
  const [client] = useState(createClient)
  return <Provider value={client}>{children}</Provider>
}

const GraphqlProvider = ({
  createClient,
  children,
}: {
  createClient: () => Client
  children: ReactNode
}) => {
  const { state } = useAuth()
  return (
    <ClientScope key={state} createClient={createClient}>
      {children}
    </ClientScope>
  )
}

export default GraphqlProvider
