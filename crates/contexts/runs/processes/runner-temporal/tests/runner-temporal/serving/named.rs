// SPDX-License-Identifier: Apache-2.0
//! How Temporal's library connects to an address that holds a name, without a name to look up: it makes a channel over the addresses that the name gave, which connects at its first call, so that what fails on the way is that call's status. No name but `localhost` is one of this machine on every system, and that one the library connects to as to a number, so what the library does is done here, over the library's own parts.

use std::net::SocketAddr;

use temporalio_client::errors::ClientConnectError;
use temporalio_client::tonic::transport::channel::Change;
use temporalio_client::tonic::transport::{Certificate, Channel, ClientTlsConfig, Endpoint};
use temporalio_common::protos::temporal::api::workflowservice::v1::GetSystemInfoRequest;
use temporalio_common::protos::temporal::api::workflowservice::v1::workflow_service_client::WorkflowServiceClient;

/// Returns the error with which the library's first call to `address` fails, where the name `name` gave that address, over TLS that the certificate `ca` verifies.
pub(crate) async fn first_call(address: SocketAddr, name: &str, ca: &[u8]) -> ClientConnectError {
    let tls = ClientTlsConfig::new()
        .ca_certificate(Certificate::from_pem(ca))
        .domain_name(name);
    let endpoint = Endpoint::from_shared(format!("https://{address}")).unwrap();
    let (channel, changes) = Channel::balance_channel(1);
    let inserted = Change::Insert(address, endpoint.tls_config(tls).unwrap());
    changes.send(inserted).await.unwrap();
    let mut service = WorkflowServiceClient::new(channel);
    let called = service.get_system_info(GetSystemInfoRequest::default());
    ClientConnectError::SystemInfoCallError(called.await.unwrap_err())
}
