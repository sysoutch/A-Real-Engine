using System.Collections;
using UnityEngine;
using UnityEngine.AI;

[RequireComponent(typeof(NavMeshAgent))]
public class Hunter : MonoBehaviour
{
    enum State { Patrol, Chase }

    [SerializeField] private Transform player;
    [SerializeField] private Transform[] waypoints;
    [SerializeField] private float sight = 4f;

    private NavMeshAgent agent;
    private State state = State.Patrol;
    private int next;

    void Awake()
    {
        agent = GetComponent<NavMeshAgent>();
        agent.speed = 5f;
        agent.angularSpeed = 720f;
        agent.stoppingDistance = 1f;
    }

    void Start()
    {
        agent.SetDestination(waypoints[next].position);
        if (NavMesh.SamplePosition(transform.position, out NavMeshHit hit, 2f, NavMesh.AllAreas))
            Debug.Log("ground at " + hit.position.y.ToString("0.0"));
        var path = new NavMeshPath();
        agent.CalculatePath(player.position, path);
        Debug.Log($"{path.status} {path.corners.Length > 2} {agent.isOnNavMesh} {agent.pathPending}");
        Debug.Log("blocked " + NavMesh.Raycast(transform.position, player.position, out hit, NavMesh.AllAreas));
    }

    void Update()
    {
        switch (state)
        {
            case State.Patrol:
                if (!agent.pathPending && agent.remainingDistance <= agent.stoppingDistance)
                {
                    Debug.Log("reached " + waypoints[next].name);
                    next = (next + 1) % waypoints.Length;
                    agent.SetDestination(waypoints[next].position);
                    if (next == 0)
                        state = State.Chase;
                }
                break;
            case State.Chase:
                agent.destination = player.position;
                if (Vector3.Distance(transform.position, player.position) < 1.8f && !agent.isStopped)
                {
                    agent.isStopped = true;
                    Debug.Log("caught, " + agent.pathStatus);
                    StartCoroutine(Rest());
                }
                break;
        }
    }

    IEnumerator Rest()
    {
        yield return new WaitForSeconds(0.5f);
        Debug.Log("rests " + (agent.velocity.magnitude < 0.01f));
        agent.enabled = false;
    }
}
