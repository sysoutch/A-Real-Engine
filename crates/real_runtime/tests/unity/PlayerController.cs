using System.Collections;
using UnityEngine;

[RequireComponent(typeof(Rigidbody))]
public class PlayerController : MonoBehaviour
{
    [Header("Movement")]
    [SerializeField] private float speed = 5f;
    [SerializeField, Range(1f, 10f)] private float jumpForce = 5f;
    [Tooltip("What counts as ground")]
    [SerializeField] private LayerMask groundMask;
    [HideInInspector] public int jumps;

    public int Score { get; private set; }

    private Rigidbody rb;
    private Vector3 input;
    private bool isGrounded;

    private void Awake()
    {
        rb = GetComponent<Rigidbody>();
        rb.constraints = RigidbodyConstraints.FreezeRotation;
    }

    private void Update()
    {
        input = new Vector3(Input.GetAxisRaw("Horizontal"), 0f, Input.GetAxisRaw("Vertical"));
        if (input.magnitude > 1f)
        {
            input.Normalize();
        }

        isGrounded = Physics.Raycast(transform.position, Vector3.down, out RaycastHit hit, 0.7f, groundMask);
        if (Input.GetKeyDown(KeyCode.Space) && isGrounded)
        {
            rb.AddForce(Vector3.up * jumpForce, ForceMode.VelocityChange);
            jumps++;
            Debug.Log("Jumped from " + hit.collider.name);
        }

        if (input != Vector3.zero)
        {
            Quaternion target = Quaternion.LookRotation(input);
            transform.rotation = Quaternion.Slerp(transform.rotation, target, 10f * Time.deltaTime);
        }
    }

    private void FixedUpdate()
    {
        Vector3 velocity = input * speed;
        velocity.y = rb.velocity.y;
        rb.velocity = velocity;
    }

    public void AddScore(int amount)
    {
        Score += amount;
        Debug.Log($"Score: {Score}");
    }

    private void OnCollisionEnter(Collision collision)
    {
        if (collision.gameObject.CompareTag("Ground"))
        {
            Debug.Log("Landed on " + collision.gameObject.name + (collision.relativeVelocity.magnitude > 1f ? " hard" : ""));
        }
    }

    private void OnCollisionExit(Collision collision)
    {
        Debug.Log("Left " + collision.transform.name);
    }

    private void OnDrawGizmosSelected()
    {
        Gizmos.color = Color.red;
        Gizmos.DrawWireSphere(transform.position, 0.7f);
    }
}
